use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::catalog::ServiceDef;
use crate::control::get_logs;
use crate::home_triage::{
    HomeTriageSnapshot, sample_audio_sink, sample_boot_error_count, sample_tunnels,
};
use crate::nixos::{NixOsSnapshot, sample_nixos};
use crate::radar::{NetMonitor, RadarSnapshot, sample_radar};
use crate::status::{ServiceStatus, get_service_status};
use crate::system::{HardwareSnapshot, sample_hardware};
use crate::systemd_explorer::{SystemdUnit, fetch_unit_logs, sample_systemd_units};
use crate::telemetry::{GpuStats, SysStats, SystemMonitor, get_gpu_stats};

const POLL_INTERVAL: Duration = Duration::from_millis(1600);

/// Controls which optional heavy samplers run based on the active TUI view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PollScope {
    #[default]
    Base,
    Radar,
    NixOs,
    Systemd,
}

#[derive(Debug, Clone)]
pub struct TelemetrySnapshot {
    pub statuses: HashMap<String, ServiceStatus>,
    pub gpu: Option<GpuStats>,
    pub sys_stats: SysStats,
    pub hardware: HardwareSnapshot,
    pub radar: RadarSnapshot,
    pub nixos: NixOsSnapshot,
    pub systemd_units: Vec<SystemdUnit>,
    pub home_triage: HomeTriageSnapshot,
}

#[derive(Debug, Clone)]
pub struct LogSnapshot {
    pub svc_id: String,
    pub lines: Vec<String>,
}

#[derive(Debug)]
pub enum WorkerCmd {
    RefreshNow,
    SetPollScope(PollScope),
    FetchLogs { svc: Arc<ServiceDef>, max_lines: usize },
    FetchUnitLogs { unit: SystemdUnit, max_lines: usize },
    Shutdown,
}

#[derive(Debug)]
pub enum WorkerEvent {
    Telemetry(Box<TelemetrySnapshot>),
    Logs(LogSnapshot),
    UnitLogs { unit_name: String, lines: Vec<String> },
}

pub struct WorkerHandle {
    tx: Sender<WorkerCmd>,
    rx: Receiver<WorkerEvent>,
    join: Option<JoinHandle<()>>,
}

impl WorkerHandle {
    pub fn spawn(services: Vec<Arc<ServiceDef>>) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel::<WorkerCmd>();
        let (ev_tx, ev_rx) = mpsc::channel::<WorkerEvent>();

        let join = thread::spawn(move || {
            let mut sys_mon = SystemMonitor::new();
            let mut net_mon = NetMonitor::new();
            let mut last_poll = Instant::now() - POLL_INTERVAL;
            let mut slow_tick: u32 = 0;
            let mut scope = PollScope::Base;
            let mut cached_gpu: Option<GpuStats> = None;
            let mut cached_nixos = NixOsSnapshot::default();
            let mut cached_radar = RadarSnapshot::default();
            let mut cached_systemd = Vec::new();
            let mut cached_home = HomeTriageSnapshot::default();

            loop {
                let wait = POLL_INTERVAL.saturating_sub(last_poll.elapsed());
                let cmd = cmd_rx.recv_timeout(wait);
                let mut do_poll = false;
                let mut force_scope = false;

                match cmd {
                    Ok(WorkerCmd::Shutdown) => break,
                    Ok(WorkerCmd::RefreshNow) => {
                        do_poll = true;
                        force_scope = true;
                    }
                    Ok(WorkerCmd::SetPollScope(next)) => {
                        if next != scope {
                            scope = next;
                            if scope != PollScope::Base {
                                do_poll = true;
                                force_scope = true;
                            }
                        }
                    }
                    Ok(WorkerCmd::FetchLogs { svc, max_lines }) => {
                        let lines = get_logs(&svc, max_lines);
                        let _ = ev_tx.send(WorkerEvent::Logs(LogSnapshot {
                            svc_id: svc.id.to_string(),
                            lines,
                        }));
                        continue;
                    }
                    Ok(WorkerCmd::FetchUnitLogs { unit, max_lines }) => {
                        let lines = fetch_unit_logs(&unit, max_lines);
                        let _ = ev_tx.send(WorkerEvent::UnitLogs {
                            unit_name: unit.name,
                            lines,
                        });
                        continue;
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        do_poll = true;
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }

                // Drain queued commands so bursty refreshes collapse into one sample
                while let Ok(extra) = cmd_rx.try_recv() {
                    match extra {
                        WorkerCmd::Shutdown => return,
                        WorkerCmd::RefreshNow => {
                            do_poll = true;
                            force_scope = true;
                        }
                        WorkerCmd::SetPollScope(next) => {
                            if next != scope {
                                scope = next;
                                if scope != PollScope::Base {
                                    do_poll = true;
                                    force_scope = true;
                                }
                            }
                        }
                        WorkerCmd::FetchLogs { svc, max_lines } => {
                            let lines = get_logs(&svc, max_lines);
                            let _ = ev_tx.send(WorkerEvent::Logs(LogSnapshot {
                                svc_id: svc.id.to_string(),
                                lines,
                            }));
                        }
                        WorkerCmd::FetchUnitLogs { unit, max_lines } => {
                            let lines = fetch_unit_logs(&unit, max_lines);
                            let _ = ev_tx.send(WorkerEvent::UnitLogs {
                                unit_name: unit.name,
                                lines,
                            });
                        }
                    }
                }

                if do_poll {
                    let mut statuses = HashMap::with_capacity(services.len());
                    for svc in &services {
                        statuses.insert(svc.id.to_string(), get_service_status(svc));
                    }
                    // GPU lane: ~4.8s (1 of every 3 ticks) or on explicit refresh
                    if force_scope || slow_tick.is_multiple_of(3) {
                        cached_gpu = get_gpu_stats();
                    }
                    let sys_stats = sys_mon.sample();
                    // Pure sysfs read (zero subprocesses)
                    let hardware = sample_hardware();

                    // View-aware on-demand polling + 3-lane Home triage
                    match scope {
                        PollScope::Base => {
                            // Medium lane (~15s): disks, ports, top procs, passive tunnels, audio sink
                            if force_scope || slow_tick.is_multiple_of(9) {
                                cached_radar = sample_radar(&mut net_mon);
                                let (tailscale_up, tunnels) = sample_tunnels();
                                cached_home.tailscale_up = tailscale_up;
                                cached_home.tunnels = tunnels;
                                cached_home.audio_sink = sample_audio_sink();
                            } else {
                                cached_radar.net = net_mon.sample();
                            }
                            // Slow lane (~60s or manual 'r'): NixOS gen/dirty + boot error count
                            if force_scope || slow_tick.is_multiple_of(38) {
                                cached_nixos = sample_nixos();
                                cached_home.boot_err_count = sample_boot_error_count();
                            }
                        }
                        PollScope::Radar => {
                            if force_scope || slow_tick.is_multiple_of(2) {
                                cached_radar = sample_radar(&mut net_mon);
                            } else {
                                cached_radar.net = net_mon.sample();
                            }
                        }
                        PollScope::NixOs => {
                            if force_scope || cached_nixos.current_gen.is_none() {
                                cached_nixos = sample_nixos();
                            }
                        }
                        PollScope::Systemd => {
                            if force_scope || slow_tick.is_multiple_of(2) {
                                cached_systemd = sample_systemd_units();
                            }
                        }
                    }

                    slow_tick = slow_tick.wrapping_add(1);
                    last_poll = Instant::now();

                    let snap = TelemetrySnapshot {
                        statuses,
                        gpu: cached_gpu.clone(),
                        sys_stats,
                        hardware,
                        radar: cached_radar.clone(),
                        nixos: cached_nixos.clone(),
                        systemd_units: cached_systemd.clone(),
                        home_triage: cached_home.clone(),
                    };
                    if ev_tx.send(WorkerEvent::Telemetry(Box::new(snap))).is_err() {
                        break;
                    }
                }
            }
        });

        Self {
            tx: cmd_tx,
            rx: ev_rx,
            join: Some(join),
        }
    }

    pub fn request_refresh(&self) {
        let _ = self.tx.send(WorkerCmd::RefreshNow);
    }

    pub fn set_poll_scope(&self, scope: PollScope) {
        let _ = self.tx.send(WorkerCmd::SetPollScope(scope));
    }

    pub fn request_logs(&self, svc: Arc<ServiceDef>, max_lines: usize) {
        let _ = self.tx.send(WorkerCmd::FetchLogs { svc, max_lines });
    }

    pub fn request_unit_logs(&self, unit: SystemdUnit, max_lines: usize) {
        let _ = self.tx.send(WorkerCmd::FetchUnitLogs { unit, max_lines });
    }

    pub fn try_recv(&self) -> Option<WorkerEvent> {
        self.rx.try_recv().ok()
    }
}

impl Drop for WorkerHandle {
    fn drop(&mut self) {
        let _ = self.tx.send(WorkerCmd::Shutdown);
        let _ = self.join.take();
    }
}
