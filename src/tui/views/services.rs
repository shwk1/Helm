use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};

use crate::catalog::SectionId;
use crate::status::ServiceState;

use crate::tui::border_kind;
use crate::tui::state::AppState;

pub(in crate::tui) fn render_services_view(f: &mut ratatui::Frame<'_>, area: Rect, app: &mut AppState, sec_id: SectionId) {
    let theme = app.theme();
    let svcs = app.services_in(sec_id);
    let svc_box_h = (svcs.len() as u16 + 3).min(area.height);
    let (svc_rect, log_rect) = if app.show_logs && area.height >= svc_box_h + 3 {
        let split = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(svc_box_h), Constraint::Min(3)])
            .split(area);
        (split[0], Some(split[1]))
    } else {
        (Rect { height: svc_box_h, ..area }, None)
    };

    let sec_title = sec_id.as_str();
    let block = Block::default()
        .borders(Borders::ALL)
        .style(Style::default().bg(theme.view_bg).fg(theme.fg))
        .border_type(border_kind(theme, false))
        .border_style(Style::default().fg(theme.muted))
        .title(Span::styled(format!(" {sec_title} "), Style::default().fg(theme.primary).add_modifier(Modifier::BOLD)))
        .title_top(Line::from(Span::styled(" Enter: toggle · o: web · l: logs · Esc: menu ", Style::default().fg(theme.muted))).right_aligned());
    let inner = block.inner(svc_rect);
    f.render_widget(block, svc_rect);

    let mut lines = Vec::with_capacity(svcs.len() + 1);
    let mut hdr = vec![
        Span::styled("   SERVICE      ", Style::default().fg(theme.muted).add_modifier(Modifier::BOLD)),
        Span::styled("STATUS                 ", Style::default().fg(theme.muted).add_modifier(Modifier::BOLD)),
    ];
    if inner.width >= 64 {
        hdr.push(Span::styled("ENDPOINT                 ", Style::default().fg(theme.muted).add_modifier(Modifier::BOLD)));
    }
    if inner.width >= 88 {
        hdr.push(Span::styled("NOTE", Style::default().fg(theme.muted).add_modifier(Modifier::BOLD)));
    }
    lines.push(Line::from(hdr));

    let sel = app.item_idx.min(svcs.len().saturating_sub(1));
    for (idx, svc) in svcs.iter().enumerate() {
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
        let st = app.statuses.get(svc.id.as_ref());
        let state = st.map(|s| s.state).unwrap_or(ServiceState::Stopped);
        let detail = st.map(|s| s.detail.as_str()).unwrap_or("STOPPED");
        let st_col = match state {
            ServiceState::Active => theme.ok,
            ServiceState::Starting => theme.warn,
            ServiceState::Stopped => theme.err,
        };
        let mut spans = vec![
            Span::styled(
                if is_sel { " > " } else { "   " },
                base.fg(if is_sel { theme.accent } else { theme.muted }).add_modifier(Modifier::BOLD),
            ),
            Span::styled(format!("{} ", svc.icon), base.fg(theme.primary).add_modifier(Modifier::BOLD)),
            Span::styled(format!("{:<11} ", svc.name), base.add_modifier(Modifier::BOLD)),
            Span::styled(
                format!("{} {:<20} ", state.dot(), detail),
                base.fg(st_col).add_modifier(Modifier::BOLD),
            ),
        ];
        if inner.width >= 64 {
            let ep = if svc.url.is_empty() { "—" } else { svc.url.as_ref() };
            let ep_col = if svc.url.is_empty() { theme.muted } else { theme.primary };
            spans.push(Span::styled(format!("{ep:<24} "), base.fg(ep_col)));
        }
        if inner.width >= 88 {
            spans.push(Span::styled(svc.note.clone(), if is_sel { base } else { Style::default().fg(theme.muted) }));
        }
        lines.push(Line::from(spans));
    }
    f.render_widget(Paragraph::new(lines), inner);

    if let (Some(l_rect), Some(svc)) = (log_rect, svcs.get(sel)) {
        app.hits.log_area = Some(l_rect);
        let log_block = Block::default()
            .borders(Borders::ALL)
            .style(Style::default().bg(theme.view_bg).fg(theme.fg))
            .border_type(border_kind(theme, false))
            .border_style(Style::default().fg(theme.warn))
            .title(Span::styled(
                format!(" LOGS · {} (PgUp/PgDn scroll) ", svc.name),
                Style::default().fg(theme.warn).add_modifier(Modifier::BOLD),
            ));
        let log_inner = log_block.inner(l_rect);
        f.render_widget(log_block, l_rect);
        let max_lines = log_inner.height.max(1) as usize;
        let total = app.cached_logs.len();
        let end = total.saturating_sub(app.log_scroll.min(total));
        let start = end.saturating_sub(max_lines);
        let log_lines: Vec<Line<'_>> = if total == 0 {
            vec![Line::from(Span::styled(" Loading logs...", Style::default().fg(theme.muted)))]
        } else {
            app.cached_logs[start..end]
                .iter()
                .map(|l| {
                    let upper = l.to_ascii_uppercase();
                    let col = if upper.contains("ERROR") || upper.contains("FATAL") || upper.contains("PANIC") {
                        theme.err
                    } else if upper.contains("WARN") {
                        theme.warn
                    } else {
                        theme.muted
                    };
                    Line::from(Span::styled(format!(" {l}"), Style::default().fg(col)))
                })
                .collect()
        };
        f.render_widget(Paragraph::new(log_lines), log_inner);
    }
}


pub(in crate::tui) fn render_systemd_explorer_view(f: &mut ratatui::Frame<'_>, area: Rect, app: &mut AppState) {
    let theme = app.theme();
    let units = &app.systemd_units;
    let list_h = if app.show_logs && area.height >= 12 {
        (area.height / 2).max(6)
    } else {
        area.height
    };
    let (list_rect, log_rect) = if app.show_logs && area.height >= 12 {
        let sp = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(list_h), Constraint::Min(4)])
            .split(area);
        (sp[0], Some(sp[1]))
    } else {
        (area, None)
    };

    let failed_cnt = units.iter().filter(|u| u.is_failed()).count();
    let title = format!(" SYSTEMD EXPLORER (failed: {failed_cnt}) ");
    let block = Block::default()
        .borders(Borders::ALL)
        .style(Style::default().bg(theme.view_bg).fg(theme.fg))
        .border_type(border_kind(theme, false))
        .border_style(Style::default().fg(if failed_cnt > 0 { theme.err } else { theme.primary }))
        .title(Span::styled(
            title,
            Style::default().fg(if failed_cnt > 0 { theme.err } else { theme.primary }).add_modifier(Modifier::BOLD),
        ))
        .title_top(Line::from(Span::styled(" Enter: restart · l: logs · Esc: back ", Style::default().fg(theme.muted))).right_aligned());
    let inner = block.inner(list_rect);
    f.render_widget(block, list_rect);

    let mut lines = vec![Line::from(Span::styled(
        "   SCOPE  STATE    UNIT                          DESCRIPTION",
        Style::default().fg(theme.muted).add_modifier(Modifier::BOLD),
    ))];
    let sel = app.item_idx.min(units.len().saturating_sub(1));
    let max_rows = inner.height.saturating_sub(1) as usize;
    let start = sel.saturating_sub(max_rows.saturating_sub(1));
    for (offset, u) in units.iter().skip(start).take(max_rows).enumerate() {
        let idx = start + offset;
        let is_sel = idx == sel;
        let row_y = inner.y + 1 + offset as u16;
        if row_y < inner.y + inner.height {
            app.hits.list_rows.push((Rect::new(inner.x, row_y, inner.width, 1), idx));
        }
        let base = if is_sel { Style::default().bg(theme.highlight_bg) } else { Style::default() };
        let st_col = if u.is_failed() { theme.err } else { theme.ok };
        let scope = if u.user_scope { "user " } else { "sys  " };
        lines.push(Line::from(vec![
            Span::styled(if is_sel { " > " } else { "   " }, base.fg(theme.accent).add_modifier(Modifier::BOLD)),
            Span::styled(format!("{scope}  "), base.fg(theme.muted)),
            Span::styled(format!("{:<8} ", u.active), base.fg(st_col).add_modifier(Modifier::BOLD)),
            Span::styled(format!("{:<29} ", u.name.chars().take(28).collect::<String>()), base.add_modifier(Modifier::BOLD)),
            Span::styled(u.description.as_str(), base.fg(theme.muted)),
        ]));
    }
    if units.is_empty() {
        lines.push(Line::from(Span::styled("   Sampling systemd units...", Style::default().fg(theme.muted))));
    }
    f.render_widget(Paragraph::new(lines), inner);

    if let (Some(l_rect), Some(u)) = (log_rect, units.get(sel)) {
        app.hits.log_area = Some(l_rect);
        let log_block = Block::default()
            .borders(Borders::ALL)
            .style(Style::default().bg(theme.view_bg).fg(theme.fg))
            .border_type(border_kind(theme, false))
            .border_style(Style::default().fg(theme.warn))
            .title(Span::styled(format!(" JOURNAL · {} ", u.name), Style::default().fg(theme.warn).add_modifier(Modifier::BOLD)));
        let l_inner = log_block.inner(l_rect);
        f.render_widget(log_block, l_rect);
        let max_l = l_inner.height.max(1) as usize;
        let total = app.unit_logs.len();
        let end = total.saturating_sub(app.log_scroll.min(total));
        let st = end.saturating_sub(max_l);
        let log_lines: Vec<Line<'_>> = app.unit_logs[st..end]
            .iter()
            .map(|l| Line::from(Span::styled(format!(" {l}"), Style::default().fg(theme.muted))))
            .collect();
        f.render_widget(Paragraph::new(log_lines), l_inner);
    }
}

