use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};

use crate::nixos::NIX_ACTIONS;
use crate::radar::format_rate_kbps;
use crate::telemetry::{make_bar, make_sparkline};

use crate::tui::border_kind;
use crate::tui::state::{AppState, usage_color};

pub(in crate::tui) fn render_nixos_view(f: &mut ratatui::Frame<'_>, area: Rect, app: &mut AppState) {
    let theme = app.theme();
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(62), Constraint::Length(1), Constraint::Percentage(38)])
        .split(area);

    // Left: NixOS actions
    let act_block = Block::default()
        .borders(Borders::ALL)
        .style(Style::default().bg(theme.view_bg).fg(theme.fg))
        .border_type(border_kind(theme, true))
        .border_style(Style::default().fg(theme.primary))
        .title(Span::styled(
            " NIXOS MANAGER · ~/nixos-config ",
            Style::default().fg(theme.primary).add_modifier(Modifier::BOLD),
        ))
        .title_top(Line::from(Span::styled(" Enter: run · Esc: menu ", Style::default().fg(theme.muted))).right_aligned());
    let inner = act_block.inner(cols[0]);
    f.render_widget(act_block, cols[0]);

    let sel = app.item_idx.min(NIX_ACTIONS.len().saturating_sub(1));
    let mut lines = vec![Line::raw("")];
    for (idx, act) in NIX_ACTIONS.iter().enumerate() {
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
        let name_tag = if act.confirm {
            format!("{} *", act.name)
        } else {
            act.name.to_string()
        };
        lines.push(Line::from(vec![
            Span::styled(
                if is_sel { " > " } else { "   " },
                base.fg(theme.accent).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("{:<2} ", act.icon),
                base.fg(if act.confirm { theme.primary } else { theme.ok }).add_modifier(Modifier::BOLD),
            ),
            Span::styled(format!("{name_tag:<20} "), base.add_modifier(Modifier::BOLD)),
            Span::styled(act.summary, base.fg(theme.muted)),
        ]));
    }
    f.render_widget(Paragraph::new(lines), inner);

    // Right: NixOS system & generations status
    let info_block = Block::default()
        .borders(Borders::ALL)
        .style(Style::default().bg(theme.view_bg).fg(theme.fg))
        .border_type(border_kind(theme, false))
        .border_style(Style::default().fg(theme.accent))
        .title(Span::styled(
            " SYSTEM & GENERATIONS ",
            Style::default().fg(theme.accent).add_modifier(Modifier::BOLD),
        ));
    let info_inner = info_block.inner(cols[2]);
    f.render_widget(info_block, cols[2]);

    let cur_gen = app
        .nixos
        .current_gen
        .map(|g| format!("#{g}"))
        .unwrap_or_else(|| "—".to_string());
    let flake_tag = if app.nixos.has_flake { "flake.nix [OK]" } else { "no flake.nix" };
    let git_tag = app.nixos.git_summary.as_deref().unwrap_or("—");
    let tool_tag = if app.nixos.has_nh { "nh [OK]" } else { "nixos-rebuild" };

    let mut r_lines = vec![
        Line::raw(""),
        Line::from(vec![
            Span::styled(" Active Gen  ", Style::default().fg(theme.muted)),
            Span::styled(cur_gen, Style::default().fg(theme.ok).add_modifier(Modifier::BOLD)),
            Span::styled(format!("  ({tool_tag})"), Style::default().fg(theme.muted)),
        ]),
        Line::from(vec![
            Span::styled(" Kernel      ", Style::default().fg(theme.muted)),
            Span::styled(app.nixos.kernel.as_str(), Style::default().add_modifier(Modifier::BOLD)),
        ]),
        Line::from(vec![
            Span::styled(" Config      ", Style::default().fg(theme.muted)),
            Span::styled(format!("{flake_tag} · git: {git_tag}"), Style::default().fg(theme.accent)),
        ]),
        Line::raw(""),
        Line::from(Span::styled(
            " Recent Generations:",
            Style::default().fg(theme.primary).add_modifier(Modifier::BOLD),
        )),
    ];
    for g in app.nixos.generations.iter().take(8) {
        let (dot, col) = if g.is_current {
            ("●", theme.ok)
        } else {
            ("○", theme.muted)
        };
        r_lines.push(Line::from(vec![
            Span::styled(format!("  {dot} system-{}-link", g.number), Style::default().fg(col)),
            if g.is_current {
                Span::styled("  (current)", Style::default().fg(theme.primary).add_modifier(Modifier::BOLD))
            } else {
                Span::raw("")
            },
        ]));
    }
    f.render_widget(Paragraph::new(r_lines), info_inner);
}


pub(in crate::tui) fn render_hardware_view(f: &mut ratatui::Frame<'_>, area: Rect, app: &mut AppState) {
    let theme = app.theme();
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(55), Constraint::Length(1), Constraint::Percentage(45)])
        .split(area);

    // Left: interactive controls
    let ctrl_block = Block::default()
        .borders(Borders::ALL)
        .style(Style::default().bg(theme.view_bg).fg(theme.fg))
        .border_type(border_kind(theme, false))
        .border_style(Style::default().fg(theme.err))
        .title(Span::styled(" CPU & ENERGÍA ROG ", Style::default().fg(theme.err).add_modifier(Modifier::BOLD)))
        .title_top(Line::from(Span::styled(" ←/→/Enter: change · Esc: back ", Style::default().fg(theme.muted))).right_aligned());
    let inner = ctrl_block.inner(cols[0]);
    f.render_widget(ctrl_block, cols[0]);

    let prof = app.hardware.asus_profile.as_deref().unwrap_or("Unknown");
    let lim = app
        .hardware
        .charge_limit_pct
        .map(|v| format!("{v}%"))
        .unwrap_or_else(|| "—".to_string());
    let cpu_freq = match (app.hardware.cpu_cur_max_mhz, app.hardware.cpu_hw_max_mhz) {
        (Some(cur), Some(max)) if cur + 30 >= max => format!("{:.2} GHz (Max)", cur as f64 / 1000.0),
        (Some(cur), _) => format!("{:.2} GHz", cur as f64 / 1000.0),
        _ => "—".to_string(),
    };
    let cpu_boost = match app.hardware.cpu_boost {
        Some(true) => "● ON".to_string(),
        Some(false) => "○ OFF".to_string(),
        None => "—".to_string(),
    };
    let cpu_gov = app
        .hardware
        .cpu_governor
        .as_deref()
        .unwrap_or("—")
        .to_string();
    let rows_data = [
        ("ASUS Power Profile", format!("◀ {prof} ▶"), "Quiet / Balanced / Performance"),
        ("Battery Charge Limit", format!("◀ {lim} ▶"), "60% / 80% / 100% (rog-g614d)"),
        ("CPU Max Frequency", format!("◀ {cpu_freq} ▶"), "←/→ ±0.2 GHz · Enter max (sudo)"),
        ("CPU Boost (Turbo)", format!("◀ {cpu_boost} ▶"), "Enter/←/→ toggle (sudo)"),
        ("CPU Governor", format!("◀ {cpu_gov} ▶"), "performance / powersave (sudo)"),
        ("CPU Reset Default", "[R] Restore Max+Boost".to_string(), "Enter restores default (sudo)"),
    ];

    let mut lines = vec![Line::raw("")];
    for (idx, (label, val, hint)) in rows_data.iter().enumerate() {
        let is_sel = idx == app.item_idx;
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
            Span::styled(if is_sel { " > " } else { "   " }, base.fg(theme.accent).add_modifier(Modifier::BOLD)),
            Span::styled(format!("{label:<22} "), base.add_modifier(Modifier::BOLD)),
            Span::styled(format!("{val:<16} "), base.fg(theme.primary).add_modifier(Modifier::BOLD)),
            Span::styled(*hint, base.fg(theme.muted)),
        ]));
    }

    lines.push(Line::raw(""));
    let bat_pct = app.hardware.battery_pct.unwrap_or(0);
    let bat_st = app.hardware.battery_status.as_deref().unwrap_or("Unknown");
    let ac_str = match app.hardware.ac_online {
        Some(true) => "AC Connected",
        Some(false) => "On Battery",
        None => "Power: —",
    };
    lines.push(Line::from(vec![
        Span::styled("   Battery  ", Style::default().fg(theme.muted)),
        Span::styled(make_bar(bat_pct as f64 / 100.0, 14), Style::default().fg(theme.ok)),
        Span::raw(format!(" {bat_pct}% ({bat_st}) · {ac_str}")),
    ]));
    if let Some(g) = &app.gpu
        && let Some(draw) = g.power_draw_w
    {
        let lim_w = g.power_limit_w.unwrap_or(140.0).max(1.0);
        lines.push(Line::from(vec![
            Span::styled("   GPU Pwr  ", Style::default().fg(theme.muted)),
            Span::styled(make_bar(draw as f64 / lim_w as f64, 14), Style::default().fg(usage_color(draw as f64 / lim_w as f64, theme))),
            Span::raw(format!(" {:.1} / {:.0} W", draw, lim_w)),
        ]));
    }
    f.render_widget(Paragraph::new(lines), inner);

    // Right: thermals + ROG fan RPMs
    let th_block = Block::default()
        .borders(Borders::ALL)
        .style(Style::default().bg(theme.view_bg).fg(theme.fg))
        .border_type(border_kind(theme, false))
        .border_style(Style::default().fg(theme.muted))
        .title(Span::styled(" THERMALS & ROG FANS ", Style::default().fg(theme.warn).add_modifier(Modifier::BOLD)));
    let th_inner = th_block.inner(cols[2]);
    f.render_widget(th_block, cols[2]);

    let mut t_lines = vec![Line::raw("")];
    if let Some(g) = &app.gpu
        && let Some(t) = g.temp
    {
        let r = (t as f64 / 95.0).clamp(0.0, 1.0);
        t_lines.push(Line::from(vec![
            Span::styled("   GPU      ", Style::default().fg(theme.muted)),
            Span::styled(make_bar(r, 12), Style::default().fg(usage_color(r, theme))),
            Span::raw(format!(" {:.0}°C", t)),
        ]));
    }
    for th in &app.hardware.thermals {
        let r = (th.temp_c as f64 / 95.0).clamp(0.0, 1.0);
        t_lines.push(Line::from(vec![
            Span::styled(format!("   {:<8} ", th.label), Style::default().fg(theme.muted)),
            Span::styled(make_bar(r, 12), Style::default().fg(usage_color(r, theme))),
            Span::raw(format!(" {}°C", th.temp_c)),
        ]));
    }
    if !app.hardware.fans.is_empty() {
        t_lines.push(Line::raw(""));
        for fan in &app.hardware.fans {
            let r = (fan.rpm as f64 / 6500.0).clamp(0.0, 1.0);
            t_lines.push(Line::from(vec![
                Span::styled(format!("   {:<8} ", fan.label), Style::default().fg(theme.accent)),
                Span::styled(make_bar(r, 12), Style::default().fg(theme.primary)),
                Span::raw(format!(" {:>4} RPM", fan.rpm)),
            ]));
        }
    }
    if t_lines.len() == 1 {
        t_lines.push(Line::from(Span::styled("   No hwmon sensors detected.", Style::default().fg(theme.muted))));
    }
    f.render_widget(Paragraph::new(t_lines), th_inner);
}


pub(in crate::tui) fn render_radar_view(f: &mut ratatui::Frame<'_>, area: Rect, app: &mut AppState) {
    let theme = app.theme();
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(44), Constraint::Length(1), Constraint::Percentage(56)])
        .split(area);

    // Left: Disks + Net
    let left_block = Block::default()
        .borders(Borders::ALL)
        .style(Style::default().bg(theme.view_bg).fg(theme.fg))
        .border_type(border_kind(theme, false))
        .border_style(Style::default().fg(theme.muted))
        .title(Span::styled(" DISKS & NETWORK ", Style::default().fg(theme.primary).add_modifier(Modifier::BOLD)));
    let l_inner = left_block.inner(cols[0]);
    f.render_widget(left_block, cols[0]);

    let mut l_lines = vec![Line::raw("")];
    for d in &app.radar.disks {
        let r = d.pct as f64 / 100.0;
        l_lines.push(Line::from(vec![
            Span::styled(format!(" {:<10} ", d.mount), Style::default().add_modifier(Modifier::BOLD)),
            Span::styled(make_bar(r, 12), Style::default().fg(usage_color(r, theme))),
            Span::raw(format!(" {:>3}% ({}/{}G)", d.pct, d.used_gb, d.total_gb)),
        ]));
    }
    l_lines.push(Line::raw(""));
    l_lines.push(Line::from(vec![
        Span::styled(" NET RX/TX  ", Style::default().fg(theme.muted)),
        Span::styled(
            format!("↓{}  ↑{}", format_rate_kbps(app.radar.net.rx_kbps), format_rate_kbps(app.radar.net.tx_kbps)),
            Style::default().fg(theme.accent).add_modifier(Modifier::BOLD),
        ),
    ]));
    l_lines.push(Line::from(vec![
        Span::styled(" TRAFFIC    ", Style::default().fg(theme.muted)),
        Span::styled(make_sparkline(&app.net_hist, 22), Style::default().fg(theme.primary)),
    ]));
    if !app.radar.ports.is_empty() {
        let port_list: Vec<String> = app
            .radar
            .ports
            .iter()
            .take(8)
            .map(|p| format!(":{}", p.port))
            .collect();
        l_lines.push(Line::raw(""));
        l_lines.push(Line::from(vec![
            Span::styled(" TCP LISTEN ", Style::default().fg(theme.muted)),
            Span::styled(port_list.join(" "), Style::default().fg(theme.primary)),
        ]));
    }
    f.render_widget(Paragraph::new(l_lines), l_inner);

    // Right: Top VRAM + RAM processes
    let right_block = Block::default()
        .borders(Borders::ALL)
        .style(Style::default().bg(theme.view_bg).fg(theme.fg))
        .border_type(border_kind(theme, false))
        .border_style(Style::default().fg(theme.primary))
        .title(Span::styled(" TOP PROCESSES (VRAM & RAM) ", Style::default().fg(theme.primary).add_modifier(Modifier::BOLD)))
        .title_top(Line::from(Span::styled(" x/Enter: kill · Esc: menu ", Style::default().fg(theme.muted))).right_aligned());
    let r_inner = right_block.inner(cols[2]);
    f.render_widget(right_block, cols[2]);

    let procs = app.radar_processes();
    let sel = app.item_idx.min(procs.len().saturating_sub(1));
    let mut r_lines = vec![Line::from(Span::styled(
        "   TYPE   PID      MEMORY     PROCESS",
        Style::default().fg(theme.muted).add_modifier(Modifier::BOLD),
    ))];
    for (idx, p) in procs.iter().enumerate() {
        let is_sel = idx == sel;
        let row_y = r_inner.y + 1 + idx as u16;
        if row_y < r_inner.y + r_inner.height {
            app.hits.list_rows.push((Rect::new(r_inner.x, row_y, r_inner.width, 1), idx));
        }
        let base = if is_sel {
            Style::default().bg(theme.highlight_bg)
        } else {
            Style::default()
        };
        let (tag, col) = if p.is_vram { ("VRAM", theme.err) } else { ("RAM ", theme.accent) };
        r_lines.push(Line::from(vec![
            Span::styled(if is_sel { " > " } else { "   " }, base.fg(theme.accent).add_modifier(Modifier::BOLD)),
            Span::styled(format!("{tag}   "), base.fg(col).add_modifier(Modifier::BOLD)),
            Span::styled(format!("{:<8} ", p.pid), base.fg(theme.muted)),
            Span::styled(format!("{:>6} MiB  ", p.mem_mb), base.add_modifier(Modifier::BOLD)),
            Span::styled(p.name.as_str(), base),
        ]));
    }
    if procs.is_empty() {
        r_lines.push(Line::from(Span::styled("   Sampling processes...", Style::default().fg(theme.muted))));
    }
    f.render_widget(Paragraph::new(r_lines), r_inner);
}

