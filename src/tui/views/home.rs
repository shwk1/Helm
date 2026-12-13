use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};

use crate::catalog::{DOMAINS, DomainId, SectionId, TOOLS, domain_by_id, subtopics_in_domain};
use crate::radar::format_rate_kbps;
use crate::status::ServiceState;

use crate::tui::border_kind;
use crate::tui::state::{AppState, domain_color};

pub(in crate::tui) fn render_domain_view(f: &mut ratatui::Frame<'_>, area: Rect, app: &mut AppState, dom_id: DomainId) {
    let theme = app.theme();
    let subs = subtopics_in_domain(dom_id);
    let dom = domain_by_id(dom_id);
    let dom_icon = dom.map(|d| d.icon).unwrap_or("*");
    let dom_title = dom.map(|d| d.title).unwrap_or(dom_id.as_str());

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(60), Constraint::Length(1), Constraint::Percentage(40)])
        .split(area);

    // Left: Sub-topics list (same clean pattern as NixOS Manager)
    let list_block = Block::default()
        .borders(Borders::ALL)
        .style(Style::default().bg(theme.view_bg).fg(theme.fg))
        .border_type(border_kind(theme, true))
        .border_style(Style::default().fg(theme.primary))
        .title(Span::styled(
            format!(" {dom_icon} {dom_title} · SUB-TEMAS "),
            Style::default().fg(theme.primary).add_modifier(Modifier::BOLD),
        ))
        .title_top(
            Line::from(Span::styled(
                format!(" Enter/1-{}: open · Esc: menu ", subs.len()),
                Style::default().fg(theme.muted),
            ))
            .right_aligned(),
        );
    let inner = list_block.inner(cols[0]);
    f.render_widget(list_block, cols[0]);

    let sel = app.item_idx.min(subs.len().saturating_sub(1));
    let mut lines = vec![Line::raw("")];
    for (idx, sub) in subs.iter().enumerate() {
        let is_sel = idx == sel;
        let row_y = inner.y + 1 + idx as u16;
        if row_y < inner.y + inner.height {
            app.hits.list_rows.push((Rect::new(inner.x, row_y, inner.width, 1), idx));
        }
        let base = if is_sel {
            Style::default().bg(theme.highlight_bg)
        } else {
            Style::default()
        };
        lines.push(Line::from(vec![
            Span::styled(
                if is_sel { " > " } else { "   " },
                base.fg(theme.accent).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("[{}] {} ", idx + 1, sub.icon),
                base.fg(theme.primary).add_modifier(Modifier::BOLD),
            ),
            Span::styled(format!("{:<22} ", sub.name), base.add_modifier(Modifier::BOLD)),
            Span::styled(sub.summary, base.fg(theme.muted)),
        ]));
    }
    f.render_widget(Paragraph::new(lines), inner);

    // Right: Live summary for this domain
    let sum_block = Block::default()
        .borders(Borders::ALL)
        .style(Style::default().bg(theme.view_bg).fg(theme.fg))
        .border_type(border_kind(theme, false))
        .border_style(Style::default().fg(theme.accent))
        .title(Span::styled(
            " LIVE SUMMARY ",
            Style::default().fg(theme.accent).add_modifier(Modifier::BOLD),
        ));
    let s_inner = sum_block.inner(cols[2]);
    f.render_widget(sum_block, cols[2]);

    let mut r_lines = vec![Line::raw("")];
    match dom_id {
        DomainId::System => {
            let prof = app.hardware.asus_profile.as_deref().unwrap_or("—");
            let cpu = app
                .hardware
                .cpu_cur_max_mhz
                .map(|m| format!("{:.2} GHz", m as f64 / 1000.0))
                .unwrap_or_else(|| "—".to_string());
            let boost = match app.hardware.cpu_boost {
                Some(true) => "ON",
                Some(false) => "OFF",
                None => "—",
            };
            let nix_gen = app
                .nixos
                .current_gen
                .map(|g| format!("#{g}"))
                .unwrap_or_else(|| "—".to_string());
            let data_disk = app
                .radar
                .disks
                .iter()
                .find(|d| d.mount == "/mnt/data")
                .map(|d| format!("{}% ({}/{}G)", d.pct, d.used_gb, d.total_gb))
                .unwrap_or_else(|| "—".to_string());
            r_lines.push(Line::from(vec![
                Span::styled(" ROG Profile ", Style::default().fg(theme.muted)),
                Span::styled(prof, Style::default().fg(theme.primary).add_modifier(Modifier::BOLD)),
            ]));
            r_lines.push(Line::from(vec![
                Span::styled(" CPU Limit   ", Style::default().fg(theme.muted)),
                Span::styled(format!("{cpu} · Boost {boost}"), Style::default().fg(theme.ok).add_modifier(Modifier::BOLD)),
            ]));
            r_lines.push(Line::from(vec![
                Span::styled(" NixOS Gen   ", Style::default().fg(theme.muted)),
                Span::styled(format!("{nix_gen} ({})", app.nixos.kernel), Style::default().fg(theme.accent).add_modifier(Modifier::BOLD)),
            ]));
            r_lines.push(Line::from(vec![
                Span::styled(" /mnt/data   ", Style::default().fg(theme.muted)),
                Span::styled(data_disk, Style::default()),
            ]));
            r_lines.push(Line::from(vec![
                Span::styled(" Network     ", Style::default().fg(theme.muted)),
                Span::styled(
                    format!("↓{}  ↑{}", format_rate_kbps(app.radar.net.rx_kbps), format_rate_kbps(app.radar.net.tx_kbps)),
                    Style::default().fg(theme.accent),
                ),
            ]));
        }
        DomainId::Services => {
            for sec in [SectionId::Ai, SectionId::Dsh, SectionId::Sys] {
                let svcs = app.services_in(sec);
                let act: Vec<&str> = svcs
                    .iter()
                    .filter(|s| app.statuses.get(s.id.as_ref()).is_some_and(|st| st.state == ServiceState::Active))
                    .map(|s| s.name.as_ref())
                    .collect();
                let col = if act.is_empty() { theme.muted } else { theme.ok };
                let detail = if act.is_empty() {
                    "idle".to_string()
                } else {
                    act.join(", ")
                };
                r_lines.push(Line::from(vec![
                    Span::styled(format!(" {:<14} ", sec.as_str()), Style::default().fg(theme.primary).add_modifier(Modifier::BOLD)),
                    Span::styled(format!("{}/{} · {detail}", act.len(), svcs.len()), Style::default().fg(col)),
                ]));
            }
        }
        DomainId::Actions => {
            r_lines.push(Line::from(vec![
                Span::styled(" Scenes      ", Style::default().fg(theme.muted)),
                Span::styled(format!("{} presets", app.scenes.len()), Style::default().fg(theme.primary).add_modifier(Modifier::BOLD)),
            ]));
            r_lines.push(Line::from(vec![
                Span::styled(" Tools       ", Style::default().fg(theme.muted)),
                Span::styled(format!("{} built-in + {} user", TOOLS.len(), app.extra_tools.len()), Style::default().fg(theme.ok)),
            ]));
        }
    }
    f.render_widget(Paragraph::new(r_lines), s_inner);
}


pub(in crate::tui) fn domain_badge_and_preview(app: &AppState, dom_id: DomainId, is_sel: bool) -> (String, Color, String, Color) {
    let theme = app.theme();
    let dc = domain_color(dom_id, theme);
    match dom_id {
        DomainId::System => {
            let nix_gen = app
                .nixos
                .current_gen
                .map(|g| format!("Gen #{g}"))
                .unwrap_or_else(|| "NixOS".to_string());
            let prof = app.hardware.asus_profile.as_deref().unwrap_or("—");
            let cpu = app
                .hardware
                .cpu_cur_max_mhz
                .map(|m| format!("{:.2}GHz", m as f64 / 1000.0))
                .unwrap_or_else(|| "CPU".to_string());
            let disk = app
                .radar
                .disks
                .iter()
                .find(|d| d.mount == "/mnt/data")
                .map(|d| format!("/mnt/data {}%", d.pct))
                .unwrap_or_default();
            (
                nix_gen,
                if is_sel { dc } else { theme.ok },
                format!("{prof} · {cpu} · {disk}"),
                theme.accent,
            )
        }
        DomainId::Services => {
            let act: Vec<&str> = app
                .services
                .iter()
                .filter(|s| app.statuses.get(s.id.as_ref()).is_some_and(|st| st.state == ServiceState::Active))
                .map(|s| s.name.as_ref())
                .collect();
            let col = if act.is_empty() { theme.muted } else { theme.ok };
            let prev = if act.is_empty() {
                "Idle · no active services".to_string()
            } else {
                act.iter().map(|n| format!("● {n}")).collect::<Vec<_>>().join("  ")
            };
            (format!("● {}/{}", act.len(), app.services.len()), col, prev, col)
        }
        DomainId::Actions => {
            let total_tools = TOOLS.len() + app.extra_tools.len();
            (
                format!("{}s · {}t", app.scenes.len(), total_tools),
                if is_sel { dc } else { theme.muted },
                "Gaming · IA/Dev · Silencio · rog-tui".to_string(),
                if is_sel { theme.ok } else { theme.muted },
            )
        }
    }
}

pub(in crate::tui) fn render_home_bento(f: &mut ratatui::Frame<'_>, area: Rect, app: &mut AppState) {
    let theme = app.theme();
    if area.width >= 72 && area.height >= 8 {
        let show_lower = area.height >= 14;
        let card_h = if show_lower { 7 } else { area.height.clamp(6, 9) };
        let rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(card_h), Constraint::Min(0)])
            .split(area);
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(33),
                Constraint::Percentage(34),
                Constraint::Percentage(33),
            ])
            .split(rows[0]);
        let card_rects = [cols[0], cols[1], cols[2]];

        for (idx, &rect) in card_rects.iter().enumerate() {
            let Some(dom) = DOMAINS.get(idx) else { continue };
            let is_sel = idx == app.menu_idx;
            app.hits.bento_cards.push((rect, idx));

            let (badge, badge_color, preview, preview_color) =
                domain_badge_and_preview(app, dom.id, is_sel);

            let border_type = border_kind(theme, is_sel);
            let border_style = if is_sel {
                Style::default().fg(theme.title_bg).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme.border)
            };
            let title_style = if is_sel {
                Style::default()
                    .bg(theme.title_bg)
                    .fg(theme.on_accent)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme.fg).add_modifier(Modifier::BOLD)
            };
            let block = Block::default()
                .borders(Borders::ALL)
                .style(Style::default().bg(theme.view_bg).fg(theme.fg))
                .border_type(border_type)
                .border_style(border_style)
                .title(Span::styled(
                    format!(" [{}] {} {} ", dom.key, dom.icon, dom.title),
                    title_style,
                ))
                .title_top(
                    Line::from(Span::styled(
                        format!(" {badge} "),
                        Style::default().fg(badge_color).add_modifier(Modifier::BOLD),
                    ))
                    .right_aligned(),
                );
            let inner = block.inner(rect);
            f.render_widget(block, rect);

            let mut lines = vec![
                Line::from(vec![
                    Span::raw(" "),
                    Span::styled(
                        dom.line1,
                        if is_sel {
                            Style::default().add_modifier(Modifier::BOLD)
                        } else {
                            Style::default().fg(theme.muted)
                        },
                    ),
                ]),
                Line::from(vec![
                    Span::raw(" "),
                    Span::styled(dom.line2, Style::default().fg(theme.muted)),
                ]),
            ];
            if inner.height >= 4 {
                lines.push(Line::raw(""));
            }
            lines.push(Line::from(vec![
                Span::raw(" "),
                Span::styled(preview, Style::default().fg(preview_color).add_modifier(Modifier::BOLD)),
            ]));
            f.render_widget(Paragraph::new(lines), inner);
        }
        if show_lower && rows[1].height >= 6 {
            render_home_lower(f, rows[1], app);
        }
    } else {
        let lines: Vec<Line<'_>> = DOMAINS
            .iter()
            .enumerate()
            .map(|(idx, dom)| {
                let is_sel = idx == app.menu_idx;
                let style = if is_sel {
                    Style::default().bg(theme.highlight_bg).add_modifier(Modifier::BOLD)
                } else {
                    Style::default()
                };
                Line::from(Span::styled(
                    format!(" {} [{}] {} {}", if is_sel { ">" } else { " " }, dom.key, dom.icon, dom.title),
                    style,
                ))
            })
            .collect();
        f.render_widget(Paragraph::new(lines), area);
    }
}

fn format_mem_mb(mb: u64) -> String {
    if mb >= 1024 {
        format!("{:.1}G", mb as f64 / 1024.0)
    } else {
        format!("{mb}M")
    }
}

fn truncate_str(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars {
        s.to_string()
    } else if max_chars <= 1 {
        "…".to_string()
    } else {
        let mut out: String = s.chars().take(max_chars - 1).collect();
        out.push('…');
        out
    }
}

fn render_home_lower(f: &mut ratatui::Frame<'_>, area: Rect, app: &mut AppState) {
    let theme = app.theme();
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(60),
            Constraint::Percentage(40),
        ])
        .split(area);

    let compact = area.height < 12;

    if compact {
        // Degraded mode: hide Top 3 procs/ports, keep System/Net + Quick Toggles + compact Alerts
        render_system_net_panel(f, cols[0], app, true);
        let r_rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(6), Constraint::Min(3)])
            .split(cols[1]);
        render_quick_toggles_panel(f, r_rows[0], app);
        render_alerts_panel(f, r_rows[1], app, true);
    } else {
        let l_rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(6), Constraint::Length(5)])
            .split(cols[0]);
        let r_rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(6), Constraint::Min(5)])
            .split(cols[1]);

        render_triage_panel(f, l_rows[0], app);
        render_system_net_panel(f, l_rows[1], app, false);
        render_quick_toggles_panel(f, r_rows[0], app);
        render_alerts_panel(f, r_rows[1], app, false);
    }
    let _ = theme;
}

fn render_triage_panel(f: &mut ratatui::Frame<'_>, area: Rect, app: &AppState) {
    let theme = app.theme();
    let block = Block::default()
        .borders(Borders::ALL)
        .style(Style::default().bg(theme.view_bg).fg(theme.fg))
        .border_type(border_kind(theme, false))
        .border_style(Style::default().fg(theme.muted))
        .title(Span::styled(
            " TRIAGE & RECURSOS ",
            Style::default().fg(theme.primary).add_modifier(Modifier::BOLD),
        ));
    let inner = block.inner(area);
    f.render_widget(block, area);

    let mut top_procs: Vec<&crate::radar::ProcessEntry> = Vec::with_capacity(3);
    for p in &app.radar.vram_procs {
        if top_procs.len() < 3 {
            top_procs.push(p);
        }
    }
    for p in &app.radar.ram_procs {
        if top_procs.len() < 3 && !top_procs.iter().any(|x| x.pid == p.pid) {
            top_procs.push(p);
        }
    }

    let mut lines = Vec::new();
    if top_procs.is_empty() {
        lines.push(Line::from(Span::styled(
            " Procesos: muestreando...",
            Style::default().fg(theme.muted),
        )));
    } else {
        for p in top_procs {
            let (tag, col) = if p.is_vram {
                ("VRAM", theme.accent)
            } else {
                ("RAM ", theme.primary)
            };
            lines.push(Line::from(vec![
                Span::styled(format!(" {tag} "), Style::default().fg(col).add_modifier(Modifier::BOLD)),
                Span::styled(
                    format!("{:<18} ", truncate_str(&p.name, 18)),
                    Style::default().add_modifier(Modifier::BOLD),
                ),
                Span::styled(format!("{:>6}", format_mem_mb(p.mem_mb)), Style::default().fg(theme.ok)),
            ]));
        }
    }

    // Active catalog ports (AI / DSH) + total listening count
    let mut active_ports = Vec::new();
    for svc in &app.services {
        if svc.port > 0
            && matches!(svc.category, SectionId::Ai | SectionId::Dsh)
            && app.radar.ports.iter().any(|p| p.port == svc.port)
        {
            active_ports.push(format!(":{} {}", svc.port, svc.name));
        }
    }
    let ports_summary = if active_ports.is_empty() {
        format!("ninguno IA/DSH ({} en escucha)", app.radar.ports.len())
    } else {
        format!("{} ({} total)", active_ports.join(" · "), app.radar.ports.len())
    };
    let max_w = inner.width.saturating_sub(10) as usize;
    lines.push(Line::from(vec![
        Span::styled(" Puertos ", Style::default().fg(theme.muted)),
        Span::styled(truncate_str(&ports_summary, max_w), Style::default().fg(theme.accent)),
    ]));

    f.render_widget(Paragraph::new(lines), inner);
}

fn render_system_net_panel(f: &mut ratatui::Frame<'_>, area: Rect, app: &AppState, compact: bool) {
    let theme = app.theme();
    let block = Block::default()
        .borders(Borders::ALL)
        .style(Style::default().bg(theme.view_bg).fg(theme.fg))
        .border_type(border_kind(theme, false))
        .border_style(Style::default().fg(theme.muted))
        .title(Span::styled(
            " SISTEMA & RED ",
            Style::default().fg(theme.accent).add_modifier(Modifier::BOLD),
        ));
    let inner = block.inner(area);
    f.render_widget(block, area);

    let nix_gen = app
        .nixos
        .current_gen
        .map(|g| format!("#{g}"))
        .unwrap_or_else(|| "—".to_string());
    let is_dirty = app
        .nixos
        .git_summary
        .as_deref()
        .is_some_and(|s| !s.is_empty() && !s.eq_ignore_ascii_case("clean"));
    let (nix_state, nix_col) = if is_dirty {
        ("dirty", theme.warn)
    } else if app.nixos.git_summary.is_some() {
        ("clean", theme.ok)
    } else {
        ("…", theme.muted)
    };

    let root_disk = app
        .radar
        .disks
        .iter()
        .find(|d| d.mount == "/")
        .map(|d| format!("/ {}G free ({}%)", d.total_gb.saturating_sub(d.used_gb), d.pct))
        .unwrap_or_else(|| "/ —".to_string());
    let data_disk = app
        .radar
        .disks
        .iter()
        .find(|d| d.mount == "/mnt/data")
        .map(|d| format!(" · /mnt/data {}G free", d.total_gb.saturating_sub(d.used_gb)))
        .unwrap_or_default();

    let (ts_lbl, ts_col) = if app.home_triage.tailscale_up {
        ("UP", theme.ok)
    } else {
        ("OFF", theme.muted)
    };
    let tunnels_str = if app.home_triage.tunnels.is_empty() {
        "sin túneles".to_string()
    } else {
        app.home_triage.tunnels.join(", ")
    };

    let lines = if compact {
        vec![Line::from(vec![
            Span::styled(format!(" Nix {nix_gen}({nix_state}) · "), Style::default().fg(nix_col)),
            Span::styled(format!("{root_disk} · "), Style::default()),
            Span::styled(format!("TS:{ts_lbl}"), Style::default().fg(ts_col)),
        ])]
    } else {
        vec![
            Line::from(vec![
                Span::styled(" NixOS   ", Style::default().fg(theme.muted)),
                Span::styled(format!("{nix_gen} "), Style::default().fg(theme.primary).add_modifier(Modifier::BOLD)),
                Span::styled(format!("[{nix_state}]"), Style::default().fg(nix_col)),
            ]),
            Line::from(vec![
                Span::styled(" Disco   ", Style::default().fg(theme.muted)),
                Span::styled(format!("{root_disk}{data_disk}"), Style::default()),
            ]),
            Line::from(vec![
                Span::styled(" Red     ", Style::default().fg(theme.muted)),
                Span::styled(format!("Tailscale {ts_lbl}"), Style::default().fg(ts_col).add_modifier(Modifier::BOLD)),
                Span::styled(format!(" · {tunnels_str}"), Style::default().fg(theme.muted)),
            ]),
        ]
    };

    f.render_widget(Paragraph::new(lines), inner);
}

fn render_quick_toggles_panel(f: &mut ratatui::Frame<'_>, area: Rect, app: &mut AppState) {
    let theme = app.theme();
    let block = Block::default()
        .borders(Borders::ALL)
        .style(Style::default().bg(theme.view_bg).fg(theme.fg))
        .border_type(border_kind(theme, false))
        .border_style(Style::default().fg(theme.border))
        .title(Span::styled(
            " CONTROL RÁPIDO ",
            Style::default().fg(theme.primary).add_modifier(Modifier::BOLD),
        ));
    let inner = block.inner(area);
    f.render_widget(block, area);

    let prof = app.hardware.asus_profile.as_deref().unwrap_or("—").to_string();
    let sink = app
        .home_triage
        .audio_sink
        .as_deref()
        .map(|s| truncate_str(s, inner.width.saturating_sub(15) as usize))
        .unwrap_or_else(|| "—".to_string());
    let tablet_on = app
        .statuses
        .get("tablet")
        .is_some_and(|st| st.state == ServiceState::Active);
    let disp_lbl = if app.home_cfg.display_cmd.is_some() {
        "custom *".to_string()
    } else if tablet_on {
        "Tablet ON *".to_string()
    } else {
        "Tablet OFF *".to_string()
    };

    let ai_svcs = app.services_in(SectionId::Ai);
    let ai_act = ai_svcs
        .iter()
        .filter(|s| app.statuses.get(s.id.as_ref()).is_some_and(|st| st.state == ServiceState::Active))
        .count();
    let ai_lbl = format!("IA: {ai_act}/{} *", ai_svcs.len());

    let rows_data: [(&str, char, String, Color); 4] = [
        ("ROG    ", 'p', prof, theme.primary),
        ("Audio  ", 'a', sink, theme.accent),
        ("Display", 'm', disp_lbl, if tablet_on { theme.ok } else { theme.muted }),
        ("Stack  ", 'i', ai_lbl, if ai_act > 0 { theme.ok } else { theme.muted }),
    ];

    let mut lines = Vec::with_capacity(4);
    for (idx, (label, key, val, col)) in rows_data.into_iter().enumerate() {
        let row_y = inner.y + idx as u16;
        if row_y < inner.y + inner.height {
            app.hits.home_actions.push((Rect::new(inner.x, row_y, inner.width, 1), key));
        }
        lines.push(Line::from(vec![
            Span::styled(
                format!(" [{key}] "),
                Style::default().fg(theme.accent).add_modifier(Modifier::BOLD),
            ),
            Span::styled(format!("{label} "), Style::default().fg(theme.muted)),
            Span::styled(val, Style::default().fg(col).add_modifier(Modifier::BOLD)),
        ]));
    }
    f.render_widget(Paragraph::new(lines), inner);
}

fn render_alerts_panel(f: &mut ratatui::Frame<'_>, area: Rect, app: &mut AppState, compact: bool) {
    let theme = app.theme();
    let block = Block::default()
        .borders(Borders::ALL)
        .style(Style::default().bg(theme.view_bg).fg(theme.fg))
        .border_type(border_kind(theme, false))
        .border_style(Style::default().fg(theme.muted))
        .title(Span::styled(
            " ESTADO & ALERTAS ",
            Style::default().fg(theme.warn).add_modifier(Modifier::BOLD),
        ));
    let inner = block.inner(area);
    f.render_widget(block, area);

    let bat_pct = app
        .hardware
        .battery_pct
        .map(|p| format!("{p}%"))
        .unwrap_or_else(|| "—".to_string());
    let ac_str = match app.hardware.ac_online {
        Some(true) => "AC",
        Some(false) => "BAT",
        None => "—",
    };
    let lim_str = app
        .hardware
        .charge_limit_pct
        .map(|l| format!(" · lim {l}%"))
        .unwrap_or_default();

    let tablet_on = app
        .statuses
        .get("tablet")
        .is_some_and(|st| st.state == ServiceState::Active);
    let (tab_lbl, tab_col) = if tablet_on {
        ("ON", theme.ok)
    } else {
        ("OFF", theme.muted)
    };

    let (err_lbl, err_col) = match app.home_triage.boot_err_count {
        Some(0) => ("0 errores (1h)".to_string(), theme.ok),
        Some(n) => (format!("{n} errores (1h)"), theme.err),
        None => ("…".to_string(), theme.muted),
    };

    let err_row_idx = if compact { 0 } else { 2 };
    let err_y = inner.y + err_row_idx as u16;
    if err_y < inner.y + inner.height {
        app.hits.home_actions.push((Rect::new(inner.x, err_y, inner.width, 1), 'e'));
    }

    let lines = if compact {
        vec![Line::from(vec![
            Span::styled(format!(" {bat_pct}({ac_str}) · Tab:{tab_lbl} · "), Style::default().fg(theme.muted)),
            Span::styled(format!("[e] {err_lbl}"), Style::default().fg(err_col).add_modifier(Modifier::BOLD)),
        ])]
    } else {
        vec![
            Line::from(vec![
                Span::styled(" Energía ", Style::default().fg(theme.muted)),
                Span::styled(format!("{bat_pct} ({ac_str}{lim_str})"), Style::default().fg(theme.ok)),
            ]),
            Line::from(vec![
                Span::styled(" Tableta ", Style::default().fg(theme.muted)),
                Span::styled(tab_lbl, Style::default().fg(tab_col).add_modifier(Modifier::BOLD)),
            ]),
            Line::from(vec![
                Span::styled(" [e] ", Style::default().fg(theme.accent).add_modifier(Modifier::BOLD)),
                Span::styled(err_lbl, Style::default().fg(err_col).add_modifier(Modifier::BOLD)),
            ]),
        ]
    };

    f.render_widget(Paragraph::new(lines), inner);
}


