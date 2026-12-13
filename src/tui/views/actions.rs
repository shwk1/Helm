use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};

use crate::catalog::TOOLS;
use crate::power::POWER_ACTIONS;

use crate::tui::border_kind;
use crate::tui::state::AppState;

pub(in crate::tui) fn render_power_view(f: &mut ratatui::Frame<'_>, area: Rect, app: &mut AppState) {
    let theme = app.theme();
    let block = Block::default()
        .borders(Borders::ALL)
        .style(Style::default().bg(theme.view_bg).fg(theme.fg))
        .border_type(border_kind(theme, false))
        .border_style(Style::default().fg(theme.err))
        .title(Span::styled(
            " ENERGÍA & SESIÓN ",
            Style::default().fg(theme.err).add_modifier(Modifier::BOLD),
        ))
        .title_top(
            Line::from(Span::styled(" Enter: run ([y/N] confirm) · Esc: back ", Style::default().fg(theme.muted)))
                .right_aligned(),
        );
    let inner = block.inner(area);
    f.render_widget(block, area);

    let sel = app.item_idx.min(POWER_ACTIONS.len().saturating_sub(1));
    let mut lines = vec![Line::raw("")];
    for (idx, act) in POWER_ACTIONS.iter().enumerate() {
        let is_sel = idx == sel;
        let row_y = inner.y + 1 + idx as u16;
        if row_y < inner.y + inner.height {
            app.hits.list_rows.push((Rect::new(inner.x, row_y, inner.width, 1), idx));
        }
        let base = if is_sel { Style::default().bg(theme.highlight_bg) } else { Style::default() };
        let name_tag = if act.confirm { format!("{} *", act.name) } else { act.name.to_string() };
        lines.push(Line::from(vec![
            Span::styled(if is_sel { " > " } else { "   " }, base.fg(theme.accent).add_modifier(Modifier::BOLD)),
            Span::styled(format!("{} ", act.icon), base.fg(if act.confirm { theme.err } else { theme.ok }).add_modifier(Modifier::BOLD)),
            Span::styled(format!("{:<24} ", name_tag), base.add_modifier(Modifier::BOLD)),
            Span::styled(act.summary, base.fg(theme.muted)),
        ]));
    }
    f.render_widget(Paragraph::new(lines), inner);
}

pub(in crate::tui) fn render_scenes_view(f: &mut ratatui::Frame<'_>, area: Rect, app: &mut AppState) {
    let theme = app.theme();
    let block = Block::default()
        .borders(Borders::ALL)
        .style(Style::default().bg(theme.view_bg).fg(theme.fg))
        .border_type(border_kind(theme, false))
        .border_style(Style::default().fg(theme.primary))
        .title(Span::styled(
            " ESCENAS (1 TECLA) ",
            Style::default().fg(theme.primary).add_modifier(Modifier::BOLD),
        ))
        .title_top(
            Line::from(Span::styled(" Enter: run · Esc: back ", Style::default().fg(theme.muted)))
                .right_aligned(),
        );
    let inner = block.inner(area);
    f.render_widget(block, area);

    let mut lines = vec![Line::from(vec![
        Span::styled("   SCENE                ", Style::default().fg(theme.muted).add_modifier(Modifier::BOLD)),
        Span::styled("ACTIONS", Style::default().fg(theme.muted).add_modifier(Modifier::BOLD)),
    ])];
    for (idx, sc) in app.scenes.iter().enumerate() {
        let is_sel = idx == app.item_idx;
        let row_y = inner.y + 1 + idx as u16;
        if row_y < inner.y + inner.height {
            app.hits.list_rows.push((Rect::new(inner.x, row_y, inner.width, 1), idx));
        }
        let base = if is_sel { Style::default().bg(theme.highlight_bg) } else { Style::default() };
        let name_tag = if sc.confirm { format!("{} *", sc.name) } else { sc.name.clone() };
        lines.push(Line::from(vec![
            Span::styled(if is_sel { " > " } else { "   " }, base.fg(theme.accent).add_modifier(Modifier::BOLD)),
            Span::styled(format!("{} {:<19} ", sc.icon, name_tag), base.add_modifier(Modifier::BOLD)),
            Span::styled(sc.summary.as_str(), base.fg(theme.muted)),
        ]));
    }
    f.render_widget(Paragraph::new(lines), inner);
}

pub(in crate::tui) fn render_tools_view(f: &mut ratatui::Frame<'_>, area: Rect, app: &mut AppState) {
    let theme = app.theme();
    let block = Block::default()
        .borders(Borders::ALL)
        .style(Style::default().bg(theme.view_bg).fg(theme.fg))
        .border_type(border_kind(theme, false))
        .border_style(Style::default().fg(theme.ok))
        .title(Span::styled(
            " HERRAMIENTAS & BACKUPS ",
            Style::default().fg(theme.ok).add_modifier(Modifier::BOLD),
        ))
        .title_top(
            Line::from(Span::styled(" Enter: run · Esc: back ", Style::default().fg(theme.muted)))
                .right_aligned(),
        );
    let inner = block.inner(area);
    f.render_widget(block, area);

    let mut lines = vec![Line::from(vec![
        Span::styled("   TOOL                 ", Style::default().fg(theme.muted).add_modifier(Modifier::BOLD)),
        Span::styled("ACTION / SUMMARY", Style::default().fg(theme.muted).add_modifier(Modifier::BOLD)),
    ])];

    let mut row_idx = 0usize;
    for tool in TOOLS {
        let is_sel = row_idx == app.item_idx;
        let row_y = inner.y + 1 + row_idx as u16;
        if row_y < inner.y + inner.height {
            app.hits.list_rows.push((Rect::new(inner.x, row_y, inner.width, 1), row_idx));
        }
        let base = if is_sel { Style::default().bg(theme.highlight_bg) } else { Style::default() };
        let icon_col = if tool.confirm { theme.err } else { theme.ok };
        let name_tag = if tool.confirm { format!("{} *", tool.name) } else { tool.name.to_string() };
        lines.push(Line::from(vec![
            Span::styled(if is_sel { " > " } else { "   " }, base.fg(theme.accent).add_modifier(Modifier::BOLD)),
            Span::styled(format!("{} ", tool.icon), base.fg(icon_col).add_modifier(Modifier::BOLD)),
            Span::styled(format!("{:<19} ", name_tag), base.add_modifier(Modifier::BOLD)),
            Span::styled(tool.summary, base.fg(theme.muted)),
        ]));
        row_idx += 1;
    }

    for tool in &app.extra_tools {
        let is_sel = row_idx == app.item_idx;
        let row_y = inner.y + 1 + row_idx as u16;
        if row_y < inner.y + inner.height {
            app.hits.list_rows.push((Rect::new(inner.x, row_y, inner.width, 1), row_idx));
        }
        let base = if is_sel { Style::default().bg(theme.highlight_bg) } else { Style::default() };
        let summary = if tool.summary.is_empty() { tool.command.as_str() } else { tool.summary.as_str() };
        lines.push(Line::from(vec![
            Span::styled(if is_sel { " > " } else { "   " }, base.fg(theme.accent).add_modifier(Modifier::BOLD)),
            Span::styled(format!("{} ", tool.icon), base.fg(theme.warn).add_modifier(Modifier::BOLD)),
            Span::styled(format!("{:<19} ", tool.name), base.add_modifier(Modifier::BOLD)),
            Span::styled(summary, base.fg(theme.muted)),
        ]));
        row_idx += 1;
    }

    f.render_widget(Paragraph::new(lines), inner);
}

