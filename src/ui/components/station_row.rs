//! A two-line station row: name + tags on the left, codec/bitrate + location on
//! the right. Station logos are added in Phase 6.

use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::models::Station;

/// Height of one row, in terminal lines.
pub const ROW_HEIGHT: u16 = 2;

/// Render a single station row into `area`. `selected` highlights the row.
pub fn render(frame: &mut Frame, area: Rect, station: &Station, selected: bool) {
    if area.height == 0 {
        return;
    }

    let bg = if selected {
        Style::default().bg(Color::Indexed(238))
    } else {
        Style::default()
    };

    let cols = Layout::horizontal([Constraint::Min(1), Constraint::Length(14)]).split(area);

    // Left: name (line 1) + tags (line 2).
    let prefix = if selected { "▸ " } else { "  " };
    let name_style = if selected {
        Style::default()
            .fg(Color::White)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(Color::Gray)
    };
    let name_line = Line::from(vec![
        Span::raw(prefix),
        Span::styled(station.name.clone(), name_style),
    ]);
    let tags = station.tag_list().join(", ");
    let tags_line = Line::from(Span::styled(
        format!("  {tags}"),
        Style::default().fg(Color::DarkGray),
    ));
    let left = Paragraph::new(vec![name_line, tags_line]).style(bg);
    frame.render_widget(left, cols[0]);

    // Right: codec/bitrate (line 1) + flag/country (line 2), right-aligned.
    let codec = station.codec.as_deref().unwrap_or("").to_uppercase();
    let badge = if codec.is_empty() {
        station.bitrate_label()
    } else {
        format!("{codec} {}", station.bitrate_label())
    };
    let location = location_label(station);
    let right = Paragraph::new(vec![
        Line::from(Span::styled(badge, Style::default().fg(Color::Cyan))),
        Line::from(Span::styled(location, Style::default().fg(Color::DarkGray))),
    ])
    .alignment(Alignment::Right)
    .style(bg);
    frame.render_widget(right, cols[1]);
}

/// `"🇦🇷 AR"`, or just the flag/code when only one is available.
fn location_label(station: &Station) -> String {
    let code = station
        .countrycode
        .as_deref()
        .map(|c| c.trim().to_uppercase())
        .filter(|c| !c.is_empty());
    match (station.flag_emoji(), code) {
        (Some(flag), Some(code)) => format!("{flag} {code}"),
        (Some(flag), None) => flag,
        (None, Some(code)) => code,
        (None, None) => String::new(),
    }
}
