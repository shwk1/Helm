use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ratatui::layout::Rect;
use ratatui::style::Color;

use crate::catalog::{
    DOMAINS, DomainId, SUBTOPICS, SectionId, ServiceDef, SubTopicId, TOOLS, ToolAction,
    build_services_with_config,
};
use crate::config::{HelmConfig, CustomToolConfig, HomeConfig};
use crate::control::ActionFeedback;
use crate::home_triage::HomeTriageSnapshot;
use crate::nixos::{NIX_ACTIONS, NixAction, NixOsSnapshot};
use crate::power::{POWER_ACTIONS, PowerAction};
use crate::radar::{ProcessEntry, RadarSnapshot};
use crate::scenes::{SceneDef, load_scenes};
use crate::status::{ServiceState, ServiceStatus};
use crate::system::HardwareSnapshot;
use crate::systemd_explorer::SystemdUnit;
use crate::telemetry::{GpuStats, SysStats, current_local_hms};
use crate::theme::{Theme, ThemeWatcher, default_kdeglobals_path};
use crate::worker::WorkerEvent;

pub(in crate::tui) const POLL_EVENT_INTERVAL: Duration = Duration::from_millis(250);
pub(in crate::tui) const LOG_POLL_INTERVAL: Duration = Duration::from_millis(2000);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::tui) enum View {
    Home,
    Domain(DomainId),
    Sub(SubTopicId),
}

#[derive(Debug, Clone)]
pub(in crate::tui) enum ConfirmAction {
    BuiltInTool(&'static ToolAction),
    CustomTool(CustomToolConfig),
    Scene(SceneDef),
    NixAction(&'static NixAction),
    PowerAction(&'static PowerAction),
    RestartUnit(SystemdUnit),
    KillProcess { pid: u32, name: String },
    HomeToggleDisplay,
    HomeToggleAiStack,
}

impl ConfirmAction {
    pub(in crate::tui) fn label(&self) -> String {
        match self {
            ConfirmAction::BuiltInTool(t) => t.name.to_string(),
            ConfirmAction::CustomTool(t) => t.name.clone(),
            ConfirmAction::Scene(s) => s.name.clone(),
            ConfirmAction::NixAction(a) => format!("NixOS: {}", a.name),
            ConfirmAction::PowerAction(p) => format!("Power: {}", p.name),
            ConfirmAction::RestartUnit(u) => format!("Restart {}", u.name),
            ConfirmAction::KillProcess { pid, name } => format!("Kill {name} (PID {pid})"),
            ConfirmAction::HomeToggleDisplay => "Toggle Monitores/Tableta".to_string(),
            ConfirmAction::HomeToggleAiStack => "Toggle Stack de IA Local".to_string(),
        }
    }
}

#[derive(Debug, Clone)]
pub(in crate::tui) enum PaletteAction {
    JumpDomain(DomainId),
    JumpSub(SubTopicId),
    RunNixAction(&'static NixAction),
    RunPowerAction(&'static PowerAction),
    ToggleService(Arc<ServiceDef>),
    RunBuiltInTool(&'static ToolAction),
    RunCustomTool(CustomToolConfig),
    RunScene(SceneDef),
    SetAsusProfile(&'static str),
    SetChargeLimit(u8),
}

#[derive(Debug, Clone)]
pub(in crate::tui) struct PaletteEntry {
    pub(in crate::tui) label: String,
    pub(in crate::tui) category: &'static str,
    pub(in crate::tui) action: PaletteAction,
}

#[derive(Debug, Default)]
pub(in crate::tui) struct HitRegions {
    pub(in crate::tui) bento_cards: Vec<(Rect, usize)>,
    pub(in crate::tui) home_actions: Vec<(Rect, char)>,
    pub(in crate::tui) list_rows: Vec<(Rect, usize)>,
    pub(in crate::tui) log_area: Option<Rect>,
}

pub(in crate::tui) struct AppState {
    pub(in crate::tui) view: View,
    pub(in crate::tui) menu_idx: usize,
    pub(in crate::tui) item_idx: usize,
    pub(in crate::tui) show_logs: bool,
    pub(in crate::tui) log_scroll: usize,
    pub(in crate::tui) cached_logs_svc: Option<String>,
    pub(in crate::tui) cached_logs: Vec<String>,
    pub(in crate::tui) last_log_req: Instant,
    pub(in crate::tui) show_help: bool,
    pub(in crate::tui) palette_open: bool,
    pub(in crate::tui) palette_query: String,
    pub(in crate::tui) palette_idx: usize,
    pub(in crate::tui) pending_confirm: Option<ConfirmAction>,
    pub(in crate::tui) feedback: ActionFeedback,
    pub(in crate::tui) services: Vec<Arc<ServiceDef>>,
    pub(in crate::tui) scenes: Vec<SceneDef>,
    pub(in crate::tui) extra_tools: Vec<CustomToolConfig>,
    pub(in crate::tui) home_cfg: HomeConfig,
    pub(in crate::tui) statuses: HashMap<String, ServiceStatus>,
    pub(in crate::tui) gpu: Option<GpuStats>,
    pub(in crate::tui) sys_stats: SysStats,
    pub(in crate::tui) hardware: HardwareSnapshot,
    pub(in crate::tui) radar: RadarSnapshot,
    pub(in crate::tui) nixos: NixOsSnapshot,
    pub(in crate::tui) home_triage: HomeTriageSnapshot,
    pub(in crate::tui) systemd_units: Vec<SystemdUnit>,
    pub(in crate::tui) unit_logs: Vec<String>,
    pub(in crate::tui) gpu_hist: VecDeque<u8>,
    pub(in crate::tui) cpu_hist: VecDeque<u8>,
    pub(in crate::tui) net_hist: VecDeque<u8>,
    pub(in crate::tui) clock_str: String,
    pub(in crate::tui) hits: HitRegions,
    pub(in crate::tui) theme_watcher: ThemeWatcher,
}

impl AppState {
    pub(in crate::tui) fn new(cfg: &HelmConfig) -> Self {
        let services = build_services_with_config(cfg);
        let scenes = load_scenes(cfg);
        let mut statuses = HashMap::with_capacity(services.len());
        for svc in &services {
            statuses.insert(
                svc.id.to_string(),
                ServiceStatus {
                    state: ServiceState::Stopped,
                    detail: "...".to_string(),
                },
            );
        }
        Self {
            view: View::Home,
            menu_idx: 0,
            item_idx: 0,
            show_logs: false,
            log_scroll: 0,
            cached_logs_svc: None,
            cached_logs: Vec::new(),
            last_log_req: Instant::now() - LOG_POLL_INTERVAL,
            show_help: false,
            palette_open: false,
            palette_query: String::new(),
            palette_idx: 0,
            pending_confirm: None,
            feedback: ActionFeedback::info(
                "Arrows/Mouse + Enter (1-3) · '/' Palette · '?' Help · 'q' Quit",
            ),
            services,
            scenes,
            extra_tools: cfg.extra_tools.clone(),
            home_cfg: cfg.home.clone(),
            statuses,
            gpu: None,
            sys_stats: SysStats {
                cpu_pct: 0,
                ram_used_mb: 0,
                ram_total_mb: 1,
                load_1m: 0.0,
            },
            hardware: HardwareSnapshot::default(),
            radar: RadarSnapshot::default(),
            nixos: NixOsSnapshot::default(),
            home_triage: HomeTriageSnapshot::default(),
            systemd_units: Vec::new(),
            unit_logs: Vec::new(),
            gpu_hist: VecDeque::with_capacity(24),
            cpu_hist: VecDeque::with_capacity(24),
            net_hist: VecDeque::with_capacity(24),
            clock_str: current_local_hms(),
            hits: HitRegions::default(),
            theme_watcher: ThemeWatcher::new(default_kdeglobals_path()),
        }
    }

    pub(in crate::tui) fn theme(&self) -> Theme {
        Theme::for_mode(self.theme_watcher.mode())
    }

    pub(in crate::tui) fn refresh_theme(&mut self) -> bool {
        self.theme_watcher.refresh()
    }

    pub(in crate::tui) fn go_view(&mut self, next: View, _forward: bool) {
        self.view = next;
    }

    pub(in crate::tui) fn services_in(&self, sec: SectionId) -> Vec<Arc<ServiceDef>> {
        self.services
            .iter()
            .filter(|s| s.category == sec)
            .cloned()
            .collect()
    }

    pub(in crate::tui) fn active_total(&self) -> usize {
        self.statuses
            .values()
            .filter(|s| s.state == ServiceState::Active)
            .count()
    }

    pub(in crate::tui) fn has_failed_service(&self) -> bool {
        self.statuses
            .values()
            .any(|s| s.detail.contains("failed"))
    }

    pub(in crate::tui) fn radar_processes(&self) -> Vec<ProcessEntry> {
        let mut all = Vec::with_capacity(self.radar.vram_procs.len() + self.radar.ram_procs.len());
        all.extend(self.radar.vram_procs.iter().cloned());
        all.extend(self.radar.ram_procs.iter().cloned());
        all
    }

    pub(in crate::tui) fn apply_worker_event(&mut self, ev: WorkerEvent) {
        match ev {
            WorkerEvent::Telemetry(snap) => {
                self.statuses = snap.statuses;
                self.gpu = snap.gpu;
                self.sys_stats = snap.sys_stats;
                self.hardware = snap.hardware;
                self.radar = snap.radar;
                self.nixos = snap.nixos;
                self.systemd_units = snap.systemd_units;
                self.home_triage = snap.home_triage;

                if let Some(g) = &self.gpu {
                    if self.gpu_hist.len() >= 24 {
                        self.gpu_hist.pop_front();
                    }
                    self.gpu_hist.push_back(g.util);
                }
                if self.cpu_hist.len() >= 24 {
                    self.cpu_hist.pop_front();
                }
                self.cpu_hist.push_back(self.sys_stats.cpu_pct);

                let total_kbps = self.radar.net.rx_kbps.saturating_add(self.radar.net.tx_kbps);
                // Logarithmic-ish scale capped at 10 MiB/s -> 100
                let net_score = ((total_kbps as f64 / 102.4).min(100.0)).round() as u8;
                if self.net_hist.len() >= 24 {
                    self.net_hist.pop_front();
                }
                self.net_hist.push_back(net_score);
            }
            WorkerEvent::Logs(log_snap) => {
                self.cached_logs_svc = Some(log_snap.svc_id);
                self.cached_logs = log_snap.lines;
            }
            WorkerEvent::UnitLogs { unit_name, lines } => {
                if self
                    .systemd_units
                    .get(self.item_idx)
                    .is_some_and(|u| u.name == unit_name)
                {
                    self.unit_logs = lines;
                }
            }
        }
    }

    pub(in crate::tui) fn build_palette_entries(&self) -> Vec<PaletteEntry> {
        let mut items = Vec::new();
        for dom in DOMAINS {
            items.push(PaletteEntry {
                label: format!("Open [{}] {}", dom.key, dom.title),
                category: "DOMAIN",
                action: PaletteAction::JumpDomain(dom.id),
            });
        }
        for sub in SUBTOPICS {
            items.push(PaletteEntry {
                label: format!("{} {} — {}", sub.icon, sub.name, sub.summary),
                category: "SECTION",
                action: PaletteAction::JumpSub(sub.id),
            });
        }
        for act in NIX_ACTIONS {
            items.push(PaletteEntry {
                label: format!("{} NixOS: {} — {}", act.icon, act.name, act.summary),
                category: "NIXOS",
                action: PaletteAction::RunNixAction(act),
            });
        }
        for act in POWER_ACTIONS {
            items.push(PaletteEntry {
                label: format!("{} Power: {} — {}", act.icon, act.name, act.summary),
                category: "POWER",
                action: PaletteAction::RunPowerAction(act),
            });
        }
        for svc in &self.services {
            let st = self
                .statuses
                .get(svc.id.as_ref())
                .map(|s| s.state.dot())
                .unwrap_or("○");
            items.push(PaletteEntry {
                label: format!("{st} Toggle {} ({})", svc.name, svc.id),
                category: "SERVICE",
                action: PaletteAction::ToggleService(svc.clone()),
            });
        }
        for sc in &self.scenes {
            items.push(PaletteEntry {
                label: format!("{} Scene: {} — {}", sc.icon, sc.name, sc.summary),
                category: "SCENE",
                action: PaletteAction::RunScene(sc.clone()),
            });
        }
        for tool in TOOLS {
            items.push(PaletteEntry {
                label: format!("{} Tool: {} — {}", tool.icon, tool.name, tool.summary),
                category: "TOOL",
                action: PaletteAction::RunBuiltInTool(tool),
            });
        }
        for tool in &self.extra_tools {
            items.push(PaletteEntry {
                label: format!("{} Tool: {}", tool.icon, tool.name),
                category: "TOOL",
                action: PaletteAction::RunCustomTool(tool.clone()),
            });
        }
        for prof in ["Quiet", "Balanced", "Performance"] {
            items.push(PaletteEntry {
                label: format!("ASUS Profile -> {prof}"),
                category: "ROG",
                action: PaletteAction::SetAsusProfile(prof),
            });
        }
        for lim in [60u8, 80, 100] {
            items.push(PaletteEntry {
                label: format!("Battery Charge Limit -> {lim}%"),
                category: "ROG",
                action: PaletteAction::SetChargeLimit(lim),
            });
        }
        items
    }

    pub(in crate::tui) fn filtered_palette(&self) -> Vec<PaletteEntry> {
        let all = self.build_palette_entries();
        filter_palette_entries(all, &self.palette_query)
    }
}

pub fn matches_fuzzy(haystack: &str, query: &str) -> bool {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return true;
    }
    let h = haystack.to_ascii_lowercase();
    q.split_whitespace().all(|tok| h.contains(tok))
}

pub(in crate::tui) fn filter_palette_entries(entries: Vec<PaletteEntry>, query: &str) -> Vec<PaletteEntry> {
    entries
        .into_iter()
        .filter(|e| matches_fuzzy(&format!("{} {}", e.category, e.label), query))
        .collect()
}

pub(in crate::tui) fn usage_color(ratio: f64, theme: Theme) -> Color {
    if ratio >= 0.85 {
        theme.err
    } else if ratio >= 0.60 {
        theme.warn
    } else {
        theme.ok
    }
}

pub(in crate::tui) fn domain_color(dom: DomainId, theme: Theme) -> Color {
    match dom {
        DomainId::Services => theme.accent,
        DomainId::System => theme.primary,
        DomainId::Actions => theme.ok,
    }
}

pub(in crate::tui) fn sub_to_service_section(sub: SubTopicId) -> Option<SectionId> {
    match sub {
        SubTopicId::ServicesAi => Some(SectionId::Ai),
        SubTopicId::ServicesDsh => Some(SectionId::Dsh),
        SubTopicId::ServicesSys => Some(SectionId::Sys),
        _ => None,
    }
}
