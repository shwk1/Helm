mod input;
mod modals;
mod state;
mod views;

use std::io::{self, Write};
use std::process::Command;
use std::time::{Duration, Instant};

use crossterm::event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Paragraph};

use crate::catalog::{SectionId, SubTopicId};
use crate::config::{HelmConfig, CustomToolConfig, load_config_checked};
use crate::control::{ActionFeedback, FeedbackKind};
use crate::radar::format_rate_kbps;
use crate::telemetry::{current_local_hms, format_gpu_line, format_sys_line, make_bar, make_sparkline};
use crate::theme::Theme;
use crate::worker::{PollScope, WorkerHandle};

pub use state::matches_fuzzy;

use input::{handle_key, handle_mouse};
use modals::{render_confirm_modal, render_help_modal, render_palette_modal};
use state::{AppState, HitRegions, LOG_POLL_INTERVAL, POLL_EVENT_INTERVAL, View, sub_to_service_section, usage_color};
use views::actions::{render_power_view, render_scenes_view, render_tools_view};
use views::home::{render_domain_view, render_home_bento};
use views::services::{render_services_view, render_systemd_explorer_view};
use views::system::{render_hardware_view, render_nixos_view, render_radar_view};

pub(in crate::tui) fn run_suspended_command(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    cmd: &[&str],
    pause: bool,
    banner: &str,
) -> i32 {
    if cmd.is_empty() {
        return 1;
    }
    let _ = disable_raw_mode();
    let _ = execute!(terminal.backend_mut(), DisableMouseCapture, LeaveAlternateScreen);
    let _ = terminal.show_cursor();

    let styled = !banner.is_empty();
    if styled {
        // Neo-Win98 header: classic navy (#000080) title bar + bright blue (#1084d0) border
        let w = crossterm::terminal::size()
            .map(|(cols, _)| cols as usize)
            .unwrap_or(84)
            .max(40);
        let inner_w = w.saturating_sub(2);
        let border = "─".repeat(inner_w);
        let title = " ■ HELM · SYSTEM EXECUTION ";
        let title_trimmed: String = title.chars().take(inner_w).collect();
        let title_pad = inner_w.saturating_sub(title_trimmed.chars().count());
        let title_l = title_pad / 2;
        let title_r = title_pad - title_l;

        let sub = format!("> {banner}");
        let sub_trimmed: String = sub.chars().take(inner_w).collect();
        let sub_pad = inner_w.saturating_sub(sub_trimmed.chars().count());
        let sub_l = sub_pad / 2;
        let sub_r = sub_pad - sub_l;

        print!("\x1b[2J\x1b[H");
        println!("\x1b[1;38;2;16;132;208m┌{border}┐");
        println!(
            "│\x1b[48;2;0;0;128;38;2;255;255;255m{}{title_trimmed}{}\x1b[0m\x1b[1;38;2;16;132;208m│",
            " ".repeat(title_l),
            " ".repeat(title_r)
        );
        println!(
            "│\x1b[38;2;230;230;230m{}{sub_trimmed}{}\x1b[38;2;16;132;208m│",
            " ".repeat(sub_l),
            " ".repeat(sub_r)
        );
        println!("└{border}┘\x1b[0m\n");
        let _ = io::stdout().flush();
    }

    let rc = Command::new(cmd[0])
        .args(&cmd[1..])
        .status()
        .ok()
        .and_then(|s| s.code())
        .unwrap_or(1);

    if pause {
        if styled {
            if rc == 0 {
                println!("\n\x1b[1;38;2;110;215;120m [OK] Finished cleanly (exit 0)\x1b[0m");
            } else {
                println!("\n\x1b[1;38;2;255;110;110m [ERR] Exited with code {rc}\x1b[0m");
            }
            print!("\x1b[1;38;2;110;185;255m > Press [Enter] to return to Helm...\x1b[0m ");
        } else {
            print!("\nPress Enter to return to Helm...");
        }
        let _ = io::stdout().flush();
        let mut buf = String::new();
        let _ = io::stdin().read_line(&mut buf);
    }

    if styled {
        print!("\x1b[0m");
        let _ = io::stdout().flush();
    }

    let _ = enable_raw_mode();
    let _ = execute!(terminal.backend_mut(), EnterAlternateScreen, EnableMouseCapture);
    let _ = terminal.hide_cursor();
    let _ = terminal.clear();
    rc
}

pub(in crate::tui) fn run_custom_tool(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    tool: &CustomToolConfig,
) -> ActionFeedback {
    let banner = format!("Running custom tool: {}", tool.name);
    let rc = run_suspended_command(terminal, &["sh", "-c", &tool.command], tool.pause, &banner);
    if rc == 0 {
        ActionFeedback::ok(format!("{} finished.", tool.name))
    } else {
        ActionFeedback::err(format!("{} exited with code {rc}.", tool.name))
    }
}

pub fn run_tui() -> io::Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    terminal.hide_cursor()?;

    let res = run_event_loop(&mut terminal);

    let _ = disable_raw_mode();
    let _ = execute!(terminal.backend_mut(), DisableMouseCapture, LeaveAlternateScreen);
    let _ = terminal.show_cursor();
    res
}

pub(in crate::tui) fn run_event_loop(terminal: &mut Terminal<CrosstermBackend<io::Stdout>>) -> io::Result<()> {
    let (cfg, cfg_err) = match load_config_checked() {
        Ok(c) => (c, None),
        Err(e) => (HelmConfig::default(), Some(e)),
    };
    let mut app = AppState::new(&cfg);
    if let Some(err) = cfg_err {
        app.feedback = ActionFeedback::err(err);
    }
    let worker = WorkerHandle::spawn(app.services.clone());
    worker.request_refresh();

    let mut last_clock = Instant::now();
    let mut last_theme_check = Instant::now();
    let mut last_scope = PollScope::Base;

    loop {
        let cur_scope = match app.view {
            View::Sub(SubTopicId::Radar) => PollScope::Radar,
            View::Sub(SubTopicId::NixOs) => PollScope::NixOs,
            View::Sub(SubTopicId::SystemdExplorer) => PollScope::Systemd,
            _ => PollScope::Base,
        };
        if cur_scope != last_scope {
            worker.set_poll_scope(cur_scope);
            last_scope = cur_scope;
        }

        while let Some(ev) = worker.try_recv() {
            app.apply_worker_event(ev);
        }

        if last_theme_check.elapsed() >= Duration::from_millis(500) {
            app.refresh_theme();
            last_theme_check = Instant::now();
        }

        if last_clock.elapsed() >= Duration::from_secs(1) {
            app.clock_str = current_local_hms();
            last_clock = Instant::now();
        }

        // Request cached logs periodically only when the log pane is visible
        if app.show_logs
            && let View::Sub(sub) = app.view
            && let Some(sec_id) = sub_to_service_section(sub)
        {
            let svcs = app.services_in(sec_id);
            if let Some(svc) = svcs.get(app.item_idx.min(svcs.len().saturating_sub(1))) {
                let svc_changed = app.cached_logs_svc.as_deref() != Some(svc.id.as_ref());
                if svc_changed || app.last_log_req.elapsed() >= LOG_POLL_INTERVAL {
                    if svc_changed {
                        app.log_scroll = 0;
                    }
                    worker.request_logs(svc.clone(), 120);
                    app.last_log_req = Instant::now();
                }
            }
        }

        app.hits = HitRegions::default();
        terminal.draw(|f| render_ui(f, &mut app))?;

        if event::poll(POLL_EVENT_INTERVAL)? {
            match event::read()? {
                Event::Key(key) if key.kind == KeyEventKind::Press => {
                    if handle_key(terminal, &mut app, key.code, key.modifiers, &worker) {
                        break;
                    }
                }
                Event::Mouse(mouse) => {
                    handle_mouse(terminal, &mut app, mouse, &worker);
                }
                Event::Resize(_, _) => {}
                _ => {}
            }
        }
    }
    Ok(())
}


pub(in crate::tui) fn render_ui(f: &mut ratatui::Frame<'_>, app: &mut AppState) {
    let area = f.area();
    if area.height < 4 || area.width < 20 {
        return;
    }

    let margin_x = if area.width >= 60 { 1 } else { 0 };
    let root = Rect {
        x: area.x + margin_x,
        y: area.y,
        width: area.width.saturating_sub(margin_x * 2),
        height: area.height,
    };

    let header_h = if root.height >= 14 && root.width >= 46 { 3 } else { 1 };

    let telemetry_h = if root.height >= 18 && root.width >= 86 {
        5
    } else if root.height >= 16 && root.width >= 54 {
        4
    } else {
        1
    };

    let footer_h = if root.height >= 4 { 2 } else { 1 };

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(header_h),
            Constraint::Length(telemetry_h),
            Constraint::Min(1),
            Constraint::Length(footer_h),
        ])
        .split(root);

    render_header(f, chunks[0], app);
    render_telemetry(f, chunks[1], app);
    render_body(f, chunks[2], app);
    render_footer(f, chunks[3], app);

    if app.palette_open {
        render_palette_modal(f, area, app);
    } else if app.show_help {
        render_help_modal(f, area, app);
    } else if let Some(action) = &app.pending_confirm {
        render_confirm_modal(f, area, app, action);
    }

    apply_surface_theme_pass(f.buffer_mut(), area, app.theme());
}

pub(in crate::tui) fn border_kind(_theme: Theme, _selected: bool) -> BorderType {
    BorderType::Plain
}

/// Pinta las celdas con `Color::Reset` con el fondo y texto de la paleta Neo-Win98 activa,
/// y garantiza texto blanco de alto contraste sobre la selección azul marino (`#000080`).
pub(in crate::tui) fn apply_surface_theme_pass(buf: &mut ratatui::buffer::Buffer, area: Rect, theme: Theme) {
    for y in area.y..area.y.saturating_add(area.height) {
        for x in area.x..area.x.saturating_add(area.width) {
            let cell = &mut buf[(x, y)];
            if cell.bg == Color::Reset {
                cell.set_bg(theme.bg);
            }
            if cell.bg == theme.highlight_bg {
                if theme.mode == crate::theme::ThemeMode::Light || cell.fg == Color::Reset {
                    cell.set_fg(theme.on_accent);
                }
            } else if cell.fg == Color::Reset {
                cell.set_fg(theme.fg);
            }
        }
    }
}

/// Construye la barra de título clásica Win98 con degradado `#000080 → #1084d0`.
fn titlebar_line(width: usize, title: &str, theme: Theme) -> Line<'static> {
    let buttons = " [_][□][×] ";
    let btn_chars = buttons.chars().count();
    let title_width = width.saturating_sub(btn_chars);

    let mut chars: Vec<char> = title.chars().take(title_width).collect();
    while chars.len() < title_width {
        chars.push(' ');
    }

    let (Color::Rgb(r0, g0, b0), Color::Rgb(r1, g1, b1)) = (theme.title_bg, theme.title_bg_end)
    else {
        return Line::from(Span::styled(
            format!("{title}{buttons}"),
            Style::default().bg(theme.title_bg).fg(theme.on_accent).add_modifier(Modifier::BOLD),
        ));
    };

    let denom = title_width.saturating_sub(1).max(1) as f32;
    let mut spans = Vec::with_capacity(chars.len() + 1);
    for (i, ch) in chars.into_iter().enumerate() {
        let t = i as f32 / denom;
        let r = (r0 as f32 + (r1 as f32 - r0 as f32) * t).round() as u8;
        let g = (g0 as f32 + (g1 as f32 - g0 as f32) * t).round() as u8;
        let b = (b0 as f32 + (b1 as f32 - b0 as f32) * t).round() as u8;
        spans.push(Span::styled(
            ch.to_string(),
            Style::default()
                .bg(Color::Rgb(r, g, b))
                .fg(theme.on_accent)
                .add_modifier(Modifier::BOLD),
        ));
    }

    if width >= btn_chars {
        spans.push(Span::styled(
            buttons,
            Style::default()
                .bg(theme.bg)
                .fg(theme.fg)
                .add_modifier(Modifier::BOLD),
        ));
    }

    Line::from(spans)
}

pub(in crate::tui) fn render_header(f: &mut ratatui::Frame<'_>, area: Rect, app: &AppState) {
    let theme = app.theme();
    let active_total = app.active_total();
    let gpu_temp = app.gpu.as_ref().and_then(|g| g.temp);
    let has_failed = app.has_failed_service();
    let (border_col, pill_col) = if has_failed || gpu_temp.is_some_and(|t| t >= 82.0) {
        (theme.err, theme.err)
    } else if gpu_temp.is_some_and(|t| t >= 72.0) {
        (theme.warn, theme.warn)
    } else {
        (
            theme.border,
            if active_total > 0 { theme.ok } else { theme.muted },
        )
    };
    let breadcrumb = match app.view {
        View::Home => "Main Menu".to_string(),
        View::Domain(id) => format!("Main Menu  >  {}", id.as_str()),
        View::Sub(sub) => format!("{}  >  {}", sub.domain().as_str(), sub.title()),
    };
    let profile_chip = app
        .hardware
        .asus_profile
        .as_deref()
        .map(|p| format!("  │  {p}"))
        .unwrap_or_default();
    let bat_chip = app
        .hardware
        .battery_pct
        .map(|b| format!("  │  BAT {b}%"))
        .unwrap_or_default();
    let pill = format!(
        " ● {active_total}/{} active{profile_chip}{bat_chip}  │  {}  │  {}",
        app.services.len(),
        theme.name,
        app.clock_str
    );
    let pill_style = Style::default().fg(pill_col).add_modifier(Modifier::BOLD);

    if area.height >= 3 {
        let rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(1), Constraint::Min(1)])
            .split(area);
        let title = titlebar_line(
            rows[0].width as usize,
            &format!(" ■ HELM · {breadcrumb}"),
            theme,
        );
        f.render_widget(Paragraph::new(title), rows[0]);

        let info_borders = if rows[1].height >= 2 {
            Borders::LEFT | Borders::RIGHT | Borders::BOTTOM
        } else {
            Borders::LEFT | Borders::RIGHT
        };
        let block = Block::default()
            .borders(info_borders)
            .border_type(border_kind(theme, false))
            .border_style(Style::default().fg(border_col))
            .style(Style::default().bg(theme.window_alt).fg(theme.fg));
        let inner = block.inner(rows[1]);
        f.render_widget(block, rows[1]);
        f.render_widget(Paragraph::new(Line::from(Span::styled(pill, pill_style))), inner);
    } else {
        let title = format!(" ■ HELM · {breadcrumb} ({active_total}/{}) · {} ", app.services.len(), theme.name);
        f.render_widget(
            Paragraph::new(title).style(
                Style::default()
                    .bg(theme.title_bg)
                    .fg(theme.on_accent)
                    .add_modifier(Modifier::BOLD),
            ),
            area,
        );
    }
}

pub(in crate::tui) fn render_telemetry(f: &mut ratatui::Frame<'_>, area: Rect, app: &AppState) {
    let theme = app.theme();
    if area.height >= 5 && area.width >= 86 {
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(55), Constraint::Percentage(45)])
            .split(area);

        // GPU card
        let gpu_right = match &app.gpu {
            Some(g) => {
                let mut parts = Vec::new();
                if let Some(t) = g.temp {
                    parts.push(format!("{:.0}°C", t));
                }
                if let Some(w) = g.power_draw_w {
                    parts.push(format!("{:.0}W", w));
                }
                if parts.is_empty() {
                    String::new()
                } else {
                    format!(" {} ", parts.join(" · "))
                }
            }
            None => String::new(),
        };
        let gpu_block = Block::default()
            .borders(Borders::ALL)
            .border_type(border_kind(theme, false))
            .border_style(Style::default().fg(theme.border))
            .style(Style::default().bg(theme.view_bg).fg(theme.fg))
            .title(Span::styled(" GPU ", Style::default().fg(theme.primary).add_modifier(Modifier::BOLD)))
            .title_top(Line::from(Span::styled(gpu_right, Style::default().fg(theme.primary).add_modifier(Modifier::BOLD))).right_aligned());
        let gpu_inner = gpu_block.inner(cols[0]);
        f.render_widget(gpu_block, cols[0]);

        let gpu_lines = if let Some(g) = &app.gpu {
            let vram_r = g.vram_used as f64 / g.vram_total.max(1) as f64;
            let util_r = g.util as f64 / 100.0;
            let bw = (gpu_inner.width as usize).saturating_sub(24).clamp(8, 18);
            let vram_gb = format!(" {:.1}/{:.1} GiB", g.vram_used as f64 / 1024.0, g.vram_total as f64 / 1024.0);
            let sp_w = (gpu_inner.width as usize).saturating_sub(14 + bw).min(14);
            let spark = if sp_w >= 4 {
                format!(" {}", make_sparkline(&app.gpu_hist, sp_w))
            } else {
                String::new()
            };
            vec![
                Line::from(vec![Span::raw(" "), Span::styled(g.name.as_str(), Style::default().add_modifier(Modifier::BOLD))]),
                Line::from(vec![
                    Span::styled(" VRAM ", Style::default().fg(theme.muted)),
                    Span::styled(make_bar(vram_r, bw), Style::default().fg(usage_color(vram_r, theme))),
                    Span::raw(vram_gb),
                ]),
                Line::from(vec![
                    Span::styled(" LOAD ", Style::default().fg(theme.muted)),
                    Span::styled(make_bar(util_r, bw), Style::default().fg(usage_color(util_r, theme))),
                    Span::raw(format!(" {:>3}%", g.util)),
                    Span::styled(spark, Style::default().fg(theme.primary)),
                ]),
            ]
        } else {
            vec![
                Line::raw(""),
                Line::from(Span::styled(" nvidia-smi unavailable", Style::default().fg(theme.muted))),
            ]
        };
        f.render_widget(Paragraph::new(gpu_lines), gpu_inner);

        // SYSTEM card
        let load_title = format!(
            " load {:.2} · ↓{} ",
            app.sys_stats.load_1m,
            format_rate_kbps(app.radar.net.rx_kbps)
        );
        let sys_block = Block::default()
            .borders(Borders::ALL)
            .border_type(border_kind(theme, false))
            .border_style(Style::default().fg(theme.border))
            .style(Style::default().bg(theme.view_bg).fg(theme.fg))
            .title(Span::styled(" SYSTEM ", Style::default().fg(theme.accent).add_modifier(Modifier::BOLD)))
            .title_top(Line::from(Span::styled(load_title, Style::default().fg(theme.accent).add_modifier(Modifier::BOLD))).right_aligned());
        let sys_inner = sys_block.inner(cols[1]);
        f.render_widget(sys_block, cols[1]);

        let cpu_r = app.sys_stats.cpu_pct as f64 / 100.0;
        let ram_r = app.sys_stats.ram_used_mb as f64 / app.sys_stats.ram_total_mb.max(1) as f64;
        let sbw = (sys_inner.width as usize).saturating_sub(20).clamp(6, 14);
        let ram_gb = format!(
            " {:.1}/{:.1}G",
            app.sys_stats.ram_used_mb as f64 / 1024.0,
            app.sys_stats.ram_total_mb as f64 / 1024.0
        );
        let sp_w2 = (sys_inner.width as usize).saturating_sub(8).clamp(4, 20);
        let sys_lines = vec![
            Line::from(vec![
                Span::styled(" CPU  ", Style::default().fg(theme.muted)),
                Span::styled(make_bar(cpu_r, sbw), Style::default().fg(usage_color(cpu_r, theme))),
                Span::raw(format!(" {:>3}%", app.sys_stats.cpu_pct)),
            ]),
            Line::from(vec![
                Span::styled(" RAM  ", Style::default().fg(theme.muted)),
                Span::styled(make_bar(ram_r, sbw), Style::default().fg(usage_color(ram_r, theme))),
                Span::raw(ram_gb),
            ]),
            Line::from(vec![
                Span::styled(" HIST ", Style::default().fg(theme.muted)),
                Span::styled(make_sparkline(&app.cpu_hist, sp_w2), Style::default().fg(theme.accent)),
            ]),
        ];
        f.render_widget(Paragraph::new(sys_lines), sys_inner);
    } else if area.height >= 4 {
        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(border_kind(theme, false))
            .border_style(Style::default().fg(theme.border))
            .style(Style::default().bg(theme.view_bg).fg(theme.fg))
            .title(Span::styled(" GPU & SYSTEM ", Style::default().fg(theme.primary).add_modifier(Modifier::BOLD)));
        let inner = block.inner(area);
        f.render_widget(block, area);
        let lines = vec![
            Line::from(Span::styled(
                format!(" {}", format_gpu_line(app.gpu.as_ref())),
                Style::default().add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                format!(" {}", format_sys_line(&app.sys_stats)),
                Style::default().fg(theme.muted),
            )),
        ];
        f.render_widget(Paragraph::new(lines), inner);
    } else {
        let compact = format!(" {} | CPU {}%", format_gpu_line(app.gpu.as_ref()), app.sys_stats.cpu_pct);
        f.render_widget(Paragraph::new(compact).style(Style::default().fg(theme.primary)), area);
    }
}

pub(in crate::tui) fn render_body(f: &mut ratatui::Frame<'_>, area: Rect, app: &mut AppState) {
    match app.view {
        View::Home => render_home_bento(f, area, app),
        View::Domain(dom_id) => render_domain_view(f, area, app, dom_id),
        View::Sub(sub @ (SubTopicId::ServicesAi | SubTopicId::ServicesDsh | SubTopicId::ServicesSys)) => {
            let sec_id = sub_to_service_section(sub).unwrap_or(SectionId::Ai);
            render_services_view(f, area, app, sec_id);
        }
        View::Sub(SubTopicId::Hardware) => render_hardware_view(f, area, app),
        View::Sub(SubTopicId::Radar) => render_radar_view(f, area, app),
        View::Sub(SubTopicId::SystemdExplorer) => render_systemd_explorer_view(f, area, app),
        View::Sub(SubTopicId::NixOs) => render_nixos_view(f, area, app),
        View::Sub(SubTopicId::Scenes) => render_scenes_view(f, area, app),
        View::Sub(SubTopicId::Tools) => render_tools_view(f, area, app),
        View::Sub(SubTopicId::Power) => render_power_view(f, area, app),
    }
}


fn render_footer(f: &mut ratatui::Frame<'_>, area: Rect, app: &AppState) {
    let theme = app.theme();
    let (icon, col) = match app.feedback.kind {
        FeedbackKind::Ok => ("OK", theme.ok),
        FeedbackKind::Info => ("i", theme.warn),
        FeedbackKind::Err => ("X", theme.err),
    };
    let status_line = Line::from(Span::styled(
        format!(" {icon} {}", app.feedback.message),
        Style::default().fg(col),
    ));

    let keys: &[(&str, &str)] = match app.view {
        View::Home => &[
            ("1-3", "Domains"),
            ("/", "Palette"),
            ("?", "Help"),
            ("q", "Quit"),
        ],
        View::Domain(_) => &[
            ("↑/↓", "Move"),
            ("Enter/1-4", "Open"),
            ("Esc", "Menu"),
            ("/", "Palette"),
            ("q", "Quit"),
        ],
        View::Sub(SubTopicId::ServicesAi | SubTopicId::ServicesDsh | SubTopicId::ServicesSys) => &[
            ("Enter", "Toggle"),
            ("o", "Web"),
            ("l", "Logs"),
            ("Esc", "Back"),
            ("m", "Menu"),
            ("q", "Quit"),
        ],
        View::Sub(SubTopicId::Hardware) => &[
            ("←/→", "Change"),
            ("Enter", "Apply"),
            ("Esc", "Back"),
            ("m", "Menu"),
            ("q", "Quit"),
        ],
        View::Sub(SubTopicId::Radar) => &[
            ("↑/↓", "Select"),
            ("x", "Kill PID"),
            ("r", "Refresh"),
            ("Esc", "Back"),
            ("m", "Menu"),
        ],
        View::Sub(SubTopicId::Power) => &[
            ("↑/↓", "Select"),
            ("Enter", "Run"),
            ("Esc", "Back"),
            ("m", "Menu"),
        ],
        View::Sub(SubTopicId::SystemdExplorer) => &[
            ("↑/↓", "Select"),
            ("Enter", "Restart"),
            ("l", "Logs"),
            ("Esc", "Back"),
            ("m", "Menu"),
        ],
        View::Sub(SubTopicId::Scenes | SubTopicId::Tools) => &[
            ("↑/↓", "Move"),
            ("Enter", "Run"),
            ("Esc", "Back"),
            ("m", "Menu"),
        ],
        View::Sub(SubTopicId::NixOs) => &[
            ("↑/↓", "Move"),
            ("Enter", "Run"),
            ("r", "Refresh"),
            ("Esc", "Back"),
            ("m", "Menu"),
        ],
    };

    let mut key_spans = vec![Span::raw(" ")];
    for (k, desc) in keys {
        key_spans.push(Span::styled(format!("[{k}]"), Style::default().fg(theme.primary).add_modifier(Modifier::BOLD)));
        key_spans.push(Span::styled(format!(" {desc}  "), Style::default().fg(theme.muted)));
    }
    let key_line = Line::from(key_spans);

    if area.height >= 2 {
        f.render_widget(Paragraph::new(vec![status_line, key_line]), area);
    } else {
        f.render_widget(Paragraph::new(key_line), area);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ThemeMode;
    use ratatui::backend::TestBackend;

    #[test]
    fn fuzzy_palette_matcher_supports_multi_token_queries() {
        assert!(matches_fuzzy("SCENE Modo Gaming — Performance", "gam perf"));
        assert!(matches_fuzzy("SERVICE Toggle ComfyUI", "comfy"));
        assert!(!matches_fuzzy("ROG Battery Charge Limit", "wifi"));
    }

    #[test]
    fn renders_neo_win98_light_and_dark_with_square_borders() {
        let cfg = HelmConfig::default();
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            let mut app = AppState::new(&cfg);
            app.theme_watcher.set_mode(mode);
            let theme = app.theme();

            let backend = TestBackend::new(110, 32);
            let mut terminal = Terminal::new(backend).unwrap();
            terminal.draw(|f| render_ui(f, &mut app)).unwrap();
            let buf = terminal.backend().buffer();

            assert_eq!(buf[(0, 0)].bg, theme.bg);
            assert_eq!(buf[(1, 0)].bg, theme.title_bg);

            let mut txt = String::new();
            for y in 0..buf.area.height {
                for x in 0..buf.area.width {
                    txt.push_str(buf[(x, y)].symbol());
                }
                txt.push('\n');
            }
            assert!(txt.contains("HELM"));
            assert!(txt.contains("[_][□][×]"));
            assert!(txt.contains(mode.label()));
            for rounded in ['╭', '╮', '╰', '╯'] {
                assert!(!txt.contains(rounded), "borde redondeado '{rounded}' encontrado en {mode:?}");
            }
        }
    }
}
