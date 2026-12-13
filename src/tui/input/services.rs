use std::io;

use crossterm::event::KeyCode;
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;

use crate::catalog::{DomainId, SectionId, SubTopicId};
use crate::control::{ActionFeedback, open_service_url, toggle_service};
use crate::worker::WorkerHandle;

use crate::tui::run_suspended_command;
use crate::tui::state::{AppState, ConfirmAction, View, sub_to_service_section};

pub(super) fn handle_services_key(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut AppState,
    sub: SubTopicId,
    code: KeyCode,
    worker: &WorkerHandle,
) {
    let sec_id = sub_to_service_section(sub).unwrap_or(SectionId::Ai);
    let svcs = app.services_in(sec_id);
    match code {
        KeyCode::Esc | KeyCode::Left | KeyCode::Backspace => {
            app.go_view(View::Domain(DomainId::Services), false);
            app.item_idx = match sub {
                SubTopicId::ServicesAi => 0,
                SubTopicId::ServicesDsh => 1,
                _ => 2,
            };
            app.show_logs = false;
            app.feedback = ActionFeedback::info("Domain: SERVICIOS & IA.");
        }
        KeyCode::Char('m') | KeyCode::Char('M') => {
            app.go_view(View::Home, false);
            app.show_logs = false;
            app.feedback = ActionFeedback::info("Main Menu.");
        }
        KeyCode::Up | KeyCode::Char('k') if !svcs.is_empty() => {
            app.item_idx = (app.item_idx + svcs.len() - 1) % svcs.len();
            app.log_scroll = 0;
        }
        KeyCode::Down | KeyCode::Char('j') if !svcs.is_empty() => {
            app.item_idx = (app.item_idx + 1) % svcs.len();
            app.log_scroll = 0;
        }
        KeyCode::Enter | KeyCode::Char(' ') if !svcs.is_empty() => {
            let svc = &svcs[app.item_idx.min(svcs.len() - 1)];
            let mut runner = |cmd: &[&str], pause: bool, banner: &str| {
                run_suspended_command(terminal, cmd, pause, banner)
            };
            app.feedback = toggle_service(svc, &mut runner);
            worker.request_refresh();
        }
        KeyCode::Char('o') | KeyCode::Char('O') if !svcs.is_empty() => {
            let svc = &svcs[app.item_idx.min(svcs.len() - 1)];
            app.feedback = open_service_url(svc);
        }
        KeyCode::Char('l') | KeyCode::Char('L') => {
            app.show_logs = !app.show_logs;
            app.log_scroll = 0;
        }
        KeyCode::PageUp if app.show_logs => {
            app.log_scroll = app.log_scroll.saturating_add(6);
        }
        KeyCode::PageDown if app.show_logs => {
            app.log_scroll = app.log_scroll.saturating_sub(6);
        }
        _ => {}
    }
}

pub(super) fn handle_systemd_key(app: &mut AppState, code: KeyCode, worker: &WorkerHandle) {
    let total = app.systemd_units.len();
    match code {
        KeyCode::Esc | KeyCode::Left | KeyCode::Backspace => {
            app.go_view(View::Domain(DomainId::Services), false);
            app.item_idx = 3;
            app.show_logs = false;
            app.feedback = ActionFeedback::info("Domain: SERVICIOS & IA.");
        }
        KeyCode::Char('m') | KeyCode::Char('M') => {
            app.go_view(View::Home, false);
            app.show_logs = false;
            app.feedback = ActionFeedback::info("Main Menu.");
        }
        KeyCode::Up | KeyCode::Char('k') if total > 0 => {
            app.item_idx = (app.item_idx + total - 1) % total;
            if app.show_logs {
                app.unit_logs = vec!["Loading journalctl...".to_string()];
                worker.request_unit_logs(app.systemd_units[app.item_idx].clone(), 40);
                app.log_scroll = 0;
            }
        }
        KeyCode::Down | KeyCode::Char('j') if total > 0 => {
            app.item_idx = (app.item_idx + 1) % total;
            if app.show_logs {
                app.unit_logs = vec!["Loading journalctl...".to_string()];
                worker.request_unit_logs(app.systemd_units[app.item_idx].clone(), 40);
                app.log_scroll = 0;
            }
        }
        KeyCode::Enter | KeyCode::Char(' ') if total > 0 => {
            let u = app.systemd_units[app.item_idx.min(total - 1)].clone();
            app.pending_confirm = Some(ConfirmAction::RestartUnit(u));
        }
        KeyCode::Char('l') | KeyCode::Char('L') if total > 0 => {
            app.show_logs = !app.show_logs;
            app.log_scroll = 0;
            if app.show_logs {
                let u = app.systemd_units[app.item_idx.min(total - 1)].clone();
                app.unit_logs = vec!["Loading journalctl...".to_string()];
                worker.request_unit_logs(u, 40);
            }
        }
        KeyCode::PageUp if app.show_logs => {
            app.log_scroll = app.log_scroll.saturating_add(5);
        }
        KeyCode::PageDown if app.show_logs => {
            app.log_scroll = app.log_scroll.saturating_sub(5);
        }
        _ => {}
    }
}
