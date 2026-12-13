mod actions;
mod services;
mod system;

use std::io;
use std::process::Command;

use crossterm::event::{KeyCode, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;

use crate::catalog::{DOMAINS, SectionId, SubTopicId, subtopics_in_domain};
use crate::control::{ActionFeedback, run_tool_action, toggle_service};
use crate::home_triage::cycle_audio_sink;
use crate::nixos::run_nix_action;
use crate::power::run_power_action;
use crate::radar::kill_process;
use crate::scenes::run_scene;
use crate::status::ServiceState;
use crate::system::{ASUS_PROFILES, set_asus_profile, set_charge_limit};
use crate::systemd_explorer::restart_systemd_unit;
use crate::worker::WorkerHandle;

use super::state::{AppState, ConfirmAction, PaletteAction, View};
use super::{run_custom_tool, run_suspended_command};

pub(in crate::tui) fn execute_confirm_action(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut AppState,
    action: ConfirmAction,
    worker: &WorkerHandle,
) {
    let mut runner = |cmd: &[&str], pause: bool, banner: &str| {
        run_suspended_command(terminal, cmd, pause, banner)
    };
    app.feedback = match action {
        ConfirmAction::BuiltInTool(tool) => run_tool_action(tool, &mut runner),
        ConfirmAction::CustomTool(tool) => run_custom_tool(terminal, &tool),
        ConfirmAction::Scene(scene) => run_scene(&scene, &app.services, &mut runner),
        ConfirmAction::NixAction(act) => run_nix_action(act, app.nixos.has_nh, &mut runner),
        ConfirmAction::PowerAction(act) => run_power_action(act),
        ConfirmAction::RestartUnit(unit) => restart_systemd_unit(&unit, &mut runner),
        ConfirmAction::KillProcess { pid, name } => kill_process(pid, &name),
        ConfirmAction::HomeToggleDisplay => {
            if let Some(cmd) = &app.home_cfg.display_cmd {
                run_quick_shell_cmd("Monitores/Tableta", cmd)
            } else if let Some(svc) = app.services.iter().find(|s| s.id == "tablet").cloned() {
                toggle_service(&svc, &mut runner)
            } else {
                ActionFeedback::err("Tablet service not found in catalog.")
            }
        }
        ConfirmAction::HomeToggleAiStack => {
            let ai_svcs = app.services_in(SectionId::Ai);
            let active_ai: Vec<_> = ai_svcs
                .iter()
                .filter(|s| {
                    app.statuses
                        .get(s.id.as_ref())
                        .is_some_and(|st| st.state == ServiceState::Active)
                })
                .cloned()
                .collect();
            if !active_ai.is_empty() {
                if let Some(scene_id) = &app.home_cfg.ai_off_scene
                    && let Some(scene) = app
                        .scenes
                        .iter()
                        .find(|s| s.id.eq_ignore_ascii_case(scene_id) || s.name.eq_ignore_ascii_case(scene_id))
                        .cloned()
                {
                    run_scene(&scene, &app.services, &mut runner)
                } else {
                    let mut stopped = 0usize;
                    for svc in &active_ai {
                        let fb = toggle_service(svc, &mut runner);
                        if fb.kind != crate::control::FeedbackKind::Err {
                            stopped += 1;
                        }
                    }
                    ActionFeedback::ok(format!("Stopped {stopped}/{} Local AI services.", active_ai.len()))
                }
            } else {
                let target_scene = app
                    .home_cfg
                    .ai_on_scene
                    .as_deref()
                    .and_then(|id| {
                        app.scenes
                            .iter()
                            .find(|s| s.id.eq_ignore_ascii_case(id) || s.name.eq_ignore_ascii_case(id))
                    })
                    .or_else(|| {
                        app.scenes
                            .iter()
                            .find(|s| s.id.contains("ai") || s.name.contains("IA"))
                    })
                    .cloned();
                if let Some(scene) = target_scene {
                    run_scene(&scene, &app.services, &mut runner)
                } else {
                    ActionFeedback::err("No Local AI scene configured in config.toml.")
                }
            }
        }
    };
    worker.request_refresh();
}

fn run_quick_shell_cmd(label: &str, cmd: &str) -> ActionFeedback {
    match Command::new("sh").args(["-c", cmd]).status() {
        Ok(s) if s.success() => ActionFeedback::ok(format!("{label}: OK.")),
        Ok(s) => ActionFeedback::err(format!("{label} exited with code {}.", s.code().unwrap_or(1))),
        Err(e) => ActionFeedback::err(format!("{label} failed: {e}")),
    }
}

pub(in crate::tui) fn execute_palette_action(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut AppState,
    action: PaletteAction,
    worker: &WorkerHandle,
) {
    match action {
        PaletteAction::JumpDomain(dom_id) => {
            app.go_view(View::Domain(dom_id), true);
            app.item_idx = 0;
            app.show_logs = false;
            if let Some(idx) = DOMAINS.iter().position(|d| d.id == dom_id) {
                app.menu_idx = idx;
            }
            app.feedback = ActionFeedback::info(format!("Domain: {}.", dom_id.as_str()));
        }
        PaletteAction::JumpSub(sub_id) => {
            app.go_view(View::Sub(sub_id), true);
            app.item_idx = 0;
            app.show_logs = false;
            app.feedback = ActionFeedback::info(format!("Section: {}.", sub_id.title()));
        }
        PaletteAction::RunNixAction(act) => {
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
        PaletteAction::RunPowerAction(act) => {
            if act.confirm {
                app.pending_confirm = Some(ConfirmAction::PowerAction(act));
            } else {
                app.feedback = run_power_action(act);
            }
        }
        PaletteAction::ToggleService(svc) => {
            let mut runner = |cmd: &[&str], pause: bool, banner: &str| {
                run_suspended_command(terminal, cmd, pause, banner)
            };
            app.feedback = toggle_service(&svc, &mut runner);
            worker.request_refresh();
        }
        PaletteAction::RunBuiltInTool(tool) => {
            if tool.confirm {
                app.pending_confirm = Some(ConfirmAction::BuiltInTool(tool));
            } else {
                let mut runner = |cmd: &[&str], pause: bool, banner: &str| {
                    run_suspended_command(terminal, cmd, pause, banner)
                };
                app.feedback = run_tool_action(tool, &mut runner);
                worker.request_refresh();
            }
        }
        PaletteAction::RunCustomTool(tool) => {
            if tool.confirm {
                app.pending_confirm = Some(ConfirmAction::CustomTool(tool));
            } else {
                app.feedback = run_custom_tool(terminal, &tool);
                worker.request_refresh();
            }
        }
        PaletteAction::RunScene(scene) => {
            if scene.confirm {
                app.pending_confirm = Some(ConfirmAction::Scene(scene));
            } else {
                let mut runner = |cmd: &[&str], pause: bool, banner: &str| {
                    run_suspended_command(terminal, cmd, pause, banner)
                };
                app.feedback = run_scene(&scene, &app.services, &mut runner);
                worker.request_refresh();
            }
        }
        PaletteAction::SetAsusProfile(p) => {
            app.feedback = set_asus_profile(p);
            worker.request_refresh();
        }
        PaletteAction::SetChargeLimit(lim) => {
            app.feedback = set_charge_limit(lim);
            worker.request_refresh();
        }
    }
}

pub(in crate::tui) fn handle_mouse(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut AppState,
    mouse: MouseEvent,
    worker: &WorkerHandle,
) {
    if app.pending_confirm.is_some() || app.palette_open || app.show_help {
        if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Right)) {
            app.pending_confirm = None;
            app.palette_open = false;
            app.show_help = false;
        }
        return;
    }

    let pos = ratatui::layout::Position {
        x: mouse.column,
        y: mouse.row,
    };

    match mouse.kind {
        MouseEventKind::Down(MouseButton::Left) => {
            if app.view == View::Home {
                for &(rect, idx) in &app.hits.bento_cards {
                    if rect.contains(pos) {
                        app.menu_idx = idx;
                        let dom = &DOMAINS[idx];
                        app.go_view(View::Domain(dom.id), true);
                        app.item_idx = 0;
                        app.show_logs = false;
                        app.feedback = ActionFeedback::info(format!("Domain: {}.", dom.title));
                        return;
                    }
                }
                let home_acts = app.hits.home_actions.clone();
                for (rect, key) in home_acts {
                    if rect.contains(pos) {
                        let _ = handle_key(
                            terminal,
                            app,
                            KeyCode::Char(key),
                            KeyModifiers::NONE,
                            worker,
                        );
                        return;
                    }
                }
            } else {
                let rows = app.hits.list_rows.clone();
                for (rect, idx) in rows {
                    if rect.contains(pos) {
                        if app.item_idx == idx {
                            let _ = handle_key(
                                terminal,
                                app,
                                KeyCode::Enter,
                                KeyModifiers::NONE,
                                worker,
                            );
                        } else {
                            app.item_idx = idx;
                        }
                        return;
                    }
                }
            }
        }
        MouseEventKind::ScrollUp => {
            if app.show_logs && app.hits.log_area.is_some_and(|r| r.contains(pos)) {
                app.log_scroll = app.log_scroll.saturating_add(3);
            } else if app.view != View::Home {
                let _ = handle_key(terminal, app, KeyCode::Up, KeyModifiers::NONE, worker);
            }
        }
        MouseEventKind::ScrollDown => {
            if app.show_logs && app.hits.log_area.is_some_and(|r| r.contains(pos)) {
                app.log_scroll = app.log_scroll.saturating_sub(3);
            } else if app.view != View::Home {
                let _ = handle_key(terminal, app, KeyCode::Down, KeyModifiers::NONE, worker);
            }
        }
        _ => {}
    }
}

/// Returns `true` when the user requests to quit.
pub(in crate::tui) fn handle_key(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut AppState,
    code: KeyCode,
    modifiers: KeyModifiers,
    worker: &WorkerHandle,
) -> bool {
    // 1. Confirm modal
    if let Some(action) = app.pending_confirm.take() {
        if matches!(code, KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter) {
            execute_confirm_action(terminal, app, action, worker);
        } else {
            app.feedback = ActionFeedback::info(format!("Cancelled '{}'.", action.label()));
        }
        return false;
    }

    // 2. Help modal
    if app.show_help {
        if matches!(code, KeyCode::Esc | KeyCode::Char('?') | KeyCode::Char('q') | KeyCode::Enter) {
            app.show_help = false;
        }
        return false;
    }

    // 3. Command Palette modal
    if app.palette_open {
        let filtered = app.filtered_palette();
        match code {
            KeyCode::Esc => {
                app.palette_open = false;
            }
            KeyCode::Up => {
                if !filtered.is_empty() {
                    app.palette_idx = (app.palette_idx + filtered.len() - 1) % filtered.len();
                }
            }
            KeyCode::Down => {
                if !filtered.is_empty() {
                    app.palette_idx = (app.palette_idx + 1) % filtered.len();
                }
            }
            KeyCode::Backspace => {
                app.palette_query.pop();
                app.palette_idx = 0;
            }
            KeyCode::Enter => {
                if let Some(entry) = filtered.get(app.palette_idx.min(filtered.len().saturating_sub(1))) {
                    let act = entry.action.clone();
                    app.palette_open = false;
                    execute_palette_action(terminal, app, act, worker);
                } else {
                    app.palette_open = false;
                }
            }
            KeyCode::Char(c) if !modifiers.contains(KeyModifiers::CONTROL) => {
                app.palette_query.push(c);
                app.palette_idx = 0;
            }
            _ => {}
        }
        return false;
    }

    // Global shortcuts
    if modifiers.contains(KeyModifiers::CONTROL) && matches!(code, KeyCode::Char('k') | KeyCode::Char('p')) {
        app.palette_open = true;
        app.palette_query.clear();
        app.palette_idx = 0;
        return false;
    }

    match code {
        KeyCode::Char('q') | KeyCode::Char('Q') => return true,
        KeyCode::Char('/') => {
            app.palette_open = true;
            app.palette_query.clear();
            app.palette_idx = 0;
            return false;
        }
        KeyCode::Char('?') => {
            app.show_help = true;
            return false;
        }
        KeyCode::Char('r') | KeyCode::Char('R') => {
            app.feedback = ActionFeedback::info("Refreshing telemetry...");
            worker.request_refresh();
            return false;
        }
        KeyCode::Char(c @ '1'..='3') if app.view == View::Home => {
            let idx = (c as usize) - ('1' as usize);
            if let Some(dom) = DOMAINS.get(idx) {
                app.go_view(View::Domain(dom.id), true);
                app.menu_idx = idx;
                app.item_idx = 0;
                app.show_logs = false;
                app.feedback = ActionFeedback::info(format!("Domain: {}.", dom.title));
            }
            return false;
        }
        _ => {}
    }

    match app.view {
        View::Home => {
            let n = DOMAINS.len();
            match code {
                KeyCode::Left | KeyCode::Char('h') | KeyCode::Up | KeyCode::Char('k') => {
                    app.menu_idx = (app.menu_idx + n - 1) % n;
                }
                KeyCode::Right | KeyCode::Char('l') | KeyCode::Down | KeyCode::Char('j') => {
                    app.menu_idx = (app.menu_idx + 1) % n;
                }
                KeyCode::Enter | KeyCode::Char(' ') => {
                    let dom = &DOMAINS[app.menu_idx.min(n - 1)];
                    app.go_view(View::Domain(dom.id), true);
                    app.item_idx = 0;
                    app.show_logs = false;
                    app.feedback = ActionFeedback::info(format!("Domain: {}.", dom.title));
                }
                KeyCode::Char('p') => {
                    let cur = app.hardware.asus_profile.as_deref().unwrap_or("");
                    let cur_idx = ASUS_PROFILES
                        .iter()
                        .position(|p| p.eq_ignore_ascii_case(cur))
                        .unwrap_or(0);
                    let next = ASUS_PROFILES[(cur_idx + 1) % ASUS_PROFILES.len()];
                    app.feedback = set_asus_profile(next);
                    worker.request_refresh();
                }
                KeyCode::Char('a') => {
                    app.feedback = if let Some(cmd) = &app.home_cfg.audio_cmd {
                        run_quick_shell_cmd("Audio", cmd)
                    } else {
                        cycle_audio_sink()
                    };
                    worker.request_refresh();
                }
                KeyCode::Char('m') => {
                    app.pending_confirm = Some(ConfirmAction::HomeToggleDisplay);
                }
                KeyCode::Char('i') => {
                    app.pending_confirm = Some(ConfirmAction::HomeToggleAiStack);
                }
                KeyCode::Char('e') => {
                    app.go_view(View::Sub(SubTopicId::SystemdExplorer), true);
                    app.item_idx = 0;
                    app.show_logs = false;
                    app.feedback = ActionFeedback::info("Section: Systemd Explorer.");
                }
                _ => {}
            }
        }
        View::Domain(dom_id) => {
            let subs = subtopics_in_domain(dom_id);
            match code {
                KeyCode::Esc | KeyCode::Left | KeyCode::Backspace | KeyCode::Char('m') | KeyCode::Char('M') => {
                    app.go_view(View::Home, false);
                    app.feedback = ActionFeedback::info("Main Menu.");
                }
                KeyCode::Up | KeyCode::Char('k') if !subs.is_empty() => {
                    app.item_idx = (app.item_idx + subs.len() - 1) % subs.len();
                }
                KeyCode::Down | KeyCode::Char('j') if !subs.is_empty() => {
                    app.item_idx = (app.item_idx + 1) % subs.len();
                }
                KeyCode::Char(c @ '1'..='9') => {
                    let idx = (c as usize) - ('1' as usize);
                    if let Some(sub) = subs.get(idx) {
                        app.go_view(View::Sub(sub.id), true);
                        app.item_idx = 0;
                        app.show_logs = false;
                        app.feedback = ActionFeedback::info(format!("Section: {}.", sub.name));
                    }
                }
                KeyCode::Enter | KeyCode::Char(' ') | KeyCode::Right | KeyCode::Char('l') => {
                    if let Some(sub) = subs.get(app.item_idx.min(subs.len().saturating_sub(1))) {
                        app.go_view(View::Sub(sub.id), true);
                        app.item_idx = 0;
                        app.show_logs = false;
                        app.feedback = ActionFeedback::info(format!("Section: {}.", sub.name));
                    }
                }
                _ => {}
            }
        }
        View::Sub(sub @ (SubTopicId::ServicesAi | SubTopicId::ServicesDsh | SubTopicId::ServicesSys)) => {
            services::handle_services_key(terminal, app, sub, code, worker);
        }
        View::Sub(SubTopicId::SystemdExplorer) => {
            services::handle_systemd_key(app, code, worker);
        }
        View::Sub(SubTopicId::Hardware) => {
            system::handle_hardware_key(terminal, app, code, worker);
        }
        View::Sub(SubTopicId::Radar) => {
            system::handle_radar_key(app, code);
        }
        View::Sub(SubTopicId::NixOs) => {
            system::handle_nixos_key(terminal, app, code, worker);
        }
        View::Sub(SubTopicId::Scenes) => {
            actions::handle_scenes_key(terminal, app, code, worker);
        }
        View::Sub(SubTopicId::Tools) => {
            actions::handle_tools_key(terminal, app, code, worker);
        }
        View::Sub(SubTopicId::Power) => {
            actions::handle_power_key(app, code);
        }
    }
    false
}
