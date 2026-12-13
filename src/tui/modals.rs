use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Paragraph, Wrap};

use super::border_kind;
use super::state::{AppState, ConfirmAction};

pub(in crate::tui) fn centered_rect(area: Rect, pct_w: u16, height: u16) -> Rect {
    let w = ((area.width as u32 * pct_w as u32) / 100).clamp(36, area.width as u32) as u16;
    let h = height.min(area.height.saturating_sub(2)).max(5);
    let x = area.x + area.width.saturating_sub(w) / 2;
    let y = area.y + area.height.saturating_sub(h) / 2;
    Rect::new(x, y, w, h)
}

pub(in crate::tui) fn render_palette_modal(f: &mut ratatui::Frame<'_>, area: Rect, app: &AppState) {
    let theme = app.theme();
    let popup = centered_rect(area, 68, 16);
    f.render_widget(Clear, popup);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Plain)
        .border_style(Style::default().fg(theme.title_bg))
        .style(Style::default().bg(theme.window_alt).fg(theme.fg))
        .title(Span::styled(
            " COMMAND PALETTE (type to filter · Enter run · Esc close) ",
            Style::default().bg(theme.title_bg).fg(theme.on_accent).add_modifier(Modifier::BOLD),
        ));
    let inner = block.inner(popup);
    f.render_widget(block, popup);

    let filtered = app.filtered_palette();
    let sel = app.palette_idx.min(filtered.len().saturating_sub(1));
    let mut lines = vec![
        Line::from(vec![
            Span::styled(" > ", Style::default().fg(theme.accent).add_modifier(Modifier::BOLD)),
            Span::styled(
                if app.palette_query.is_empty() {
                    "Search services, NixOS, scenes, ROG profiles..."
                } else {
                    app.palette_query.as_str()
                },
                if app.palette_query.is_empty() {
                    Style::default().fg(theme.muted)
                } else {
                    Style::default().add_modifier(Modifier::BOLD)
                },
            ),
        ]),
        Line::from(Span::styled("─".repeat(inner.width as usize), Style::default().fg(theme.muted))),
    ];

    let max_rows = inner.height.saturating_sub(2) as usize;
    let start = sel.saturating_sub(max_rows.saturating_sub(1));
    for (offset, item) in filtered.iter().skip(start).take(max_rows).enumerate() {
        let idx = start + offset;
        let is_sel = idx == sel;
        let base = if is_sel { Style::default().bg(theme.highlight_bg) } else { Style::default() };
        lines.push(Line::from(vec![
            Span::styled(if is_sel { " > " } else { "   " }, base.fg(theme.accent).add_modifier(Modifier::BOLD)),
            Span::styled(format!("[{:<7}] ", item.category), base.fg(theme.warn).add_modifier(Modifier::BOLD)),
            Span::styled(item.label.as_str(), base),
        ]));
    }
    if filtered.is_empty() {
        lines.push(Line::from(Span::styled("   No matching actions.", Style::default().fg(theme.muted))));
    }
    f.render_widget(Paragraph::new(lines), inner);
}

pub(in crate::tui) fn render_confirm_modal(f: &mut ratatui::Frame<'_>, area: Rect, app: &AppState, action: &ConfirmAction) {
    let theme = app.theme();
    let popup = centered_rect(area, 56, 7);
    f.render_widget(Clear, popup);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Plain)
        .border_style(Style::default().fg(theme.err))
        .style(Style::default().bg(theme.window_alt).fg(theme.fg))
        .title(Span::styled(
            " [!] CONFIRM ACTION ",
            Style::default().bg(theme.err).fg(theme.on_accent).add_modifier(Modifier::BOLD),
        ));
    let inner = block.inner(popup);
    f.render_widget(block, popup);

    let lines = vec![
        Line::raw(""),
        Line::from(vec![
            Span::raw(" Execute: "),
            Span::styled(action.label(), Style::default().fg(theme.primary).add_modifier(Modifier::BOLD)),
            Span::raw(" ?"),
        ]),
        Line::raw(""),
        Line::from(vec![
            Span::styled(" [y / Enter] ", Style::default().fg(theme.ok).add_modifier(Modifier::BOLD)),
            Span::raw("Confirm    "),
            Span::styled(" [n / Esc] ", Style::default().fg(theme.err).add_modifier(Modifier::BOLD)),
            Span::raw("Cancel"),
        ]),
    ];
    f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);
}

pub(in crate::tui) fn render_help_modal(f: &mut ratatui::Frame<'_>, area: Rect, app: &AppState) {
    let theme = app.theme();
    let popup = centered_rect(area, 64, 15);
    f.render_widget(Clear, popup);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(border_kind(theme, false))
        .border_style(Style::default().fg(theme.title_bg))
        .style(Style::default().bg(theme.window_alt).fg(theme.fg))
        .title(Span::styled(
            " ? HELM — SHORTCUTS ",
            Style::default().bg(theme.title_bg).fg(theme.on_accent).add_modifier(Modifier::BOLD),
        ));
    let inner = block.inner(popup);
    f.render_widget(block, popup);

    let lines = vec![
        Line::from(Span::styled(" Navigation & Global", Style::default().fg(theme.primary).add_modifier(Modifier::BOLD))),
        Line::from("  1-3 / Click   Open any of the 3 Domains (Services, System, Actions)"),
        Line::from("  / or Ctrl+K   Open fuzzy Command Palette"),
        Line::from("  r             Force immediate telemetry refresh"),
        Line::from("  Esc / q       Back to Main Menu / Quit (keeps services running)"),
        Line::raw(""),
        Line::from(Span::styled(" Inside Sections", Style::default().fg(theme.primary).add_modifier(Modifier::BOLD))),
        Line::from("  Enter / Space Toggle service, run scene/tool/NixOS action"),
        Line::from("  ← / →         Adjust ASUS Profile, Charge Limit, CPU Freq/Boost/Gov"),
        Line::from("  o / l         Open Web UI / Toggle cached Logs (PgUp/PgDn scroll)"),
        Line::from("  x (Radar)     Send SIGTERM to selected VRAM/RAM process"),
    ];
    f.render_widget(Paragraph::new(lines), inner);
}

