use std::io;

use crossterm::event::KeyCode;
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;

use crate::catalog::DomainId;
use crate::control::ActionFeedback;
use crate::nixos::{NIX_ACTIONS, run_nix_action};
use crate::system::{
    cycle_asus_profile, cycle_charge_limit, reset_cpu_defaults, set_asus_profile, set_charge_limit,
    set_cpu_boost, set_cpu_governor, set_cpu_max_freq_mhz,
};
use crate::worker::WorkerHandle;

use crate::tui::run_suspended_command;
use crate::tui::state::{AppState, ConfirmAction, View};

pub(super) fn handle_hardware_key(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut AppState,
    code: KeyCode,
    worker: &WorkerHandle,
) {
    const HW_ITEMS: usize = 6; // 0: ROG Profile, 1: Battery Limit, 2: CPU Freq, 3: Boost, 4: Gov, 5: Reset
    match code {
        KeyCode::Esc | KeyCode::Backspace => {
            app.go_view(View::Domain(DomainId::System), false);
            app.item_idx = 0;
            app.feedback = ActionFeedback::info("Domain: SISTEMA & HARDWARE.");
        }
        KeyCode::Char('m') | KeyCode::Char('M') => {
            app.go_view(View::Home, false);
            app.feedback = ActionFeedback::info("Main Menu.");
        }
        KeyCode::Up | KeyCode::Char('k') => {
            app.item_idx = (app.item_idx + HW_ITEMS - 1) % HW_ITEMS;
        }
        KeyCode::Down | KeyCode::Char('j') => {
            app.item_idx = (app.item_idx + 1) % HW_ITEMS;
        }
        KeyCode::Enter | KeyCode::Char(' ') => {
            let mut runner = |cmd: &[&str], pause: bool, banner: &str| {
                run_suspended_command(terminal, cmd, pause, banner)
            };
            app.feedback = match app.item_idx {
                0 => cycle_asus_profile(app.hardware.asus_profile.as_deref()),
                1 => cycle_charge_limit(app.hardware.charge_limit_pct),
                2 => reset_cpu_defaults(app.hardware.cpu_hw_max_mhz, &mut runner),
                3 => set_cpu_boost(!app.hardware.cpu_boost.unwrap_or(true), &mut runner),
                4 => {
                    let next = if app.hardware.cpu_governor.as_deref() == Some("performance") {
                        "powersave"
                    } else {
                        "performance"
                    };
                    set_cpu_governor(next, &mut runner)
                }
                5 => reset_cpu_defaults(app.hardware.cpu_hw_max_mhz, &mut runner),
                _ => ActionFeedback::info("No action."),
            };
            worker.request_refresh();
        }
        KeyCode::Right | KeyCode::Char('l') => {
            let mut runner = |cmd: &[&str], pause: bool, banner: &str| {
                run_suspended_command(terminal, cmd, pause, banner)
            };
            app.feedback = match app.item_idx {
                0 => cycle_asus_profile(app.hardware.asus_profile.as_deref()),
                1 => cycle_charge_limit(app.hardware.charge_limit_pct),
                2 => {
                    let min = app.hardware.cpu_hw_min_mhz.unwrap_or(800);
                    let max = app.hardware.cpu_hw_max_mhz.unwrap_or(5400);
                    let cur = app.hardware.cpu_cur_max_mhz.unwrap_or(max);
                    set_cpu_max_freq_mhz(cur.saturating_add(200), min, max, &mut runner)
                }
                3 => set_cpu_boost(true, &mut runner),
                4 => set_cpu_governor("performance", &mut runner),
                _ => ActionFeedback::info("Press Enter to reset CPU defaults."),
            };
            worker.request_refresh();
        }
        KeyCode::Left | KeyCode::Char('h') => {
            let mut runner = |cmd: &[&str], pause: bool, banner: &str| {
                run_suspended_command(terminal, cmd, pause, banner)
            };
            app.feedback = match app.item_idx {
                0 => {
                    let cur = app.hardware.asus_profile.as_deref().unwrap_or("Balanced");
                    let prev = match cur {
                        "Quiet" => "Performance",
                        "Performance" => "Balanced",
                        _ => "Quiet",
                    };
                    set_asus_profile(prev)
                }
                1 => {
                    let prev = match app.hardware.charge_limit_pct {
                        Some(60) => 100,
                        Some(100) => 80,
                        _ => 60,
                    };
                    set_charge_limit(prev)
                }
                2 => {
                    let min = app.hardware.cpu_hw_min_mhz.unwrap_or(800);
                    let max = app.hardware.cpu_hw_max_mhz.unwrap_or(5400);
                    let cur = app.hardware.cpu_cur_max_mhz.unwrap_or(max);
                    set_cpu_max_freq_mhz(cur.saturating_sub(200), min, max, &mut runner)
                }
                3 => set_cpu_boost(false, &mut runner),
                4 => set_cpu_governor("powersave", &mut runner),
                _ => ActionFeedback::info("Press Enter to reset CPU defaults."),
            };
            worker.request_refresh();
        }
        _ => {}
    }
}

pub(super) fn handle_radar_key(app: &mut AppState, code: KeyCode) {
    let procs = app.radar_processes();
    match code {
        KeyCode::Esc | KeyCode::Left | KeyCode::Backspace => {
            app.go_view(View::Domain(DomainId::System), false);
            app.item_idx = 1;
            app.feedback = ActionFeedback::info("Domain: SISTEMA & HARDWARE.");
        }
        KeyCode::Char('m') | KeyCode::Char('M') => {
            app.go_view(View::Home, false);
            app.feedback = ActionFeedback::info("Main Menu.");
        }
        KeyCode::Up | KeyCode::Char('k') if !procs.is_empty() => {
            app.item_idx = (app.item_idx + procs.len() - 1) % procs.len();
        }
        KeyCode::Down | KeyCode::Char('j') if !procs.is_empty() => {
            app.item_idx = (app.item_idx + 1) % procs.len();
        }
        KeyCode::Char('x') | KeyCode::Char('X') | KeyCode::Enter if !procs.is_empty() => {
            let p = &procs[app.item_idx.min(procs.len() - 1)];
            app.pending_confirm = Some(ConfirmAction::KillProcess {
                pid: p.pid,
                name: p.name.clone(),
            });
        }
        _ => {}
    }
}

pub(super) fn handle_nixos_key(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut AppState,
    code: KeyCode,
    worker: &WorkerHandle,
) {
    match code {
        KeyCode::Esc | KeyCode::Left | KeyCode::Backspace => {
            app.go_view(View::Domain(DomainId::System), false);
            app.item_idx = 2;
            app.feedback = ActionFeedback::info("Domain: SISTEMA & HARDWARE.");
        }
        KeyCode::Char('m') | KeyCode::Char('M') => {
            app.go_view(View::Home, false);
            app.feedback = ActionFeedback::info("Main Menu.");
        }
        KeyCode::Up | KeyCode::Char('k') => {
            app.item_idx = (app.item_idx + NIX_ACTIONS.len() - 1) % NIX_ACTIONS.len();
        }
        KeyCode::Down | KeyCode::Char('j') => {
            app.item_idx = (app.item_idx + 1) % NIX_ACTIONS.len();
        }
        KeyCode::Enter | KeyCode::Char(' ') => {
            let act = &NIX_ACTIONS[app.item_idx.min(NIX_ACTIONS.len() - 1)];
            if act.confirm {
                app.pending_confirm = Some(ConfirmAction::NixAction(act));
            } else {
                let mut runner = |cmd: &[&str], pause: bool, banner: &str| {
                    run_suspended_command(terminal, cmd, pause, banner)
                };
                app.feedback = run_nix_action(act, app.nixos.has_nh, &mut runner);
                worker.request_refresh();
            }
        }
        _ => {}
    }
}
