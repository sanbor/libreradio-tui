//! The always-visible bottom bar.
//!
//! Phase 1 renders a static idle placeholder; live playback state arrives in
//! Phase 2.

use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Color, Style};
use ratatui::widgets::Paragraph;

const HINTS: &str = "[f:fav] [space:pause] [s:stop] [←:prev] [→:next] [?:help]";

/// Render the two-line mini player bar into `area`.
pub fn render(frame: &mut Frame, area: Rect) {
    let rows = Layout::vertical([Constraint::Length(1), Constraint::Length(1)]).split(area);

    // Idle placeholder (per SPEC): centered "No station playing" on line 1.
    let status = Paragraph::new("No station playing")
        .style(Style::default().fg(Color::DarkGray))
        .alignment(Alignment::Center);
    frame.render_widget(status, rows[0]);

    let hints = Paragraph::new(HINTS).style(Style::default().fg(Color::DarkGray));
    frame.render_widget(hints, rows[1]);
}
