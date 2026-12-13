use std::io;

use crossterm::event::KeyCode;
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;

use crate::catalog::{DomainId, TOOLS};
use crate::control::{ActionFeedback, run_tool_action};
use crate::power::{POWER_ACTIONS, run_power_action};
use crate::scenes::run_scene;
use crate::worker::WorkerHandle;

use crate::tui::state::{AppState, ConfirmAction, View};
use crate::tui::{run_custom_tool, run_suspended_command};

pub(super) fn handle_scenes_key(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut AppState,
    code: KeyCode,
    worker: &WorkerHandle,
) {
    let total = app.scenes.len();
    match code {
        KeyCode::Esc | KeyCode::Left | KeyCode::Backspace => {
            app.go_view(View::Domain(DomainId::Actions), false);
            app.item_idx = 0;
            app.feedback = ActionFeedback::info("Domain: ESCENAS & ACCIONES.");
        }
        KeyCode::Char('m') | KeyCode::Char('M') => {
            app.go_view(View::Home, false);
            app.feedback = ActionFeedback::info("Main Menu.");
        }
        KeyCode::Up | KeyCode::Char('k') if total > 0 => {
            app.item_idx = (app.item_idx + total - 1) % total;
        }
        KeyCode::Down | KeyCode::Char('j') if total > 0 => {
            app.item_idx = (app.item_idx + 1) % total;
        }
        KeyCode::Enter | KeyCode::Char(' ') if total > 0 => {
            let scene = app.scenes[app.item_idx.min(total - 1)].clone();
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
        _ => {}
    }
}

pub(super) fn handle_tools_key(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut AppState,
    code: KeyCode,
    worker: &WorkerHandle,
) {
    let total = TOOLS.len() + app.extra_tools.len();
    match code {
        KeyCode::Esc | KeyCode::Left | KeyCode::Backspace => {
            app.go_view(View::Domain(DomainId::Actions), false);
            app.item_idx = 1;
            app.feedback = ActionFeedback::info("Domain: ESCENAS & ACCIONES.");
        }
        KeyCode::Char('m') | KeyCode::Char('M') => {
            app.go_view(View::Home, false);
            app.feedback = ActionFeedback::info("Main Menu.");
        }
        KeyCode::Up | KeyCode::Char('k') if total > 0 => {
            app.item_idx = (app.item_idx + total - 1) % total;
        }
        KeyCode::Down | KeyCode::Char('j') if total > 0 => {
            app.item_idx = (app.item_idx + 1) % total;
        }
        KeyCode::Enter | KeyCode::Char(' ') if total > 0 => {
            let idx = app.item_idx.min(total - 1);
            if idx < TOOLS.len() {
                let tool = &TOOLS[idx];
                if tool.confirm {
                    app.pending_confirm = Some(ConfirmAction::BuiltInTool(tool));
                } else {
                    let mut runner = |cmd: &[&str], pause: bool, banner: &str| {
                        run_suspended_command(terminal, cmd, pause, banner)
                    };
                    app.feedback = run_tool_action(tool, &mut runner);
                    worker.request_refresh();
                }
            } else {
                let tool = app.extra_tools[idx - TOOLS.len()].clone();
                if tool.confirm {
                    app.pending_confirm = Some(ConfirmAction::CustomTool(tool));
                } else {
                    app.feedback = run_custom_tool(terminal, &tool);
                    worker.request_refresh();
                }
            }
        }
        _ => {}
    }
}

pub(super) fn handle_power_key(app: &mut AppState, code: KeyCode) {
    let total = POWER_ACTIONS.len();
    match code {
        KeyCode::Esc | KeyCode::Left | KeyCode::Backspace => {
            app.go_view(View::Domain(DomainId::Actions), false);
            app.item_idx = 2;
            app.feedback = ActionFeedback::info("Domain: ESCENAS & ACCIONES.");
        }
        KeyCode::Char('m') | KeyCode::Char('M') => {
            app.go_view(View::Home, false);
            app.feedback = ActionFeedback::info("Main Menu.");
        }
        KeyCode::Up | KeyCode::Char('k') => {
            app.item_idx = (app.item_idx + total - 1) % total;
        }
        KeyCode::Down | KeyCode::Char('j') => {
            app.item_idx = (app.item_idx + 1) % total;
        }
        KeyCode::Enter | KeyCode::Char(' ') => {
            let act = &POWER_ACTIONS[app.item_idx.min(total - 1)];
            if act.confirm {
                app.pending_confirm = Some(ConfirmAction::PowerAction(act));
            } else {
                app.feedback = run_power_action(act);
            }
        }
        _ => {}
    }
}
