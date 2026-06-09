//! Root three-zone layout: tab bar, content area, mini player.

use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::app::{App, Tab};
use crate::ui::components::mini_player;
use crate::ui::screens::home;

/// Split the frame into tab bar (1) / content (rest) / mini player (2) and draw.
pub fn render(frame: &mut Frame, app: &App) {
    let chunks = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(2),
    ])
    .split(frame.area());

    render_tab_bar(frame, chunks[0], app.active_tab);
    render_content(frame, chunks[1], app);
    mini_player::render(frame, chunks[2]);
}

fn render_tab_bar(frame: &mut Frame, area: Rect, active: Tab) {
    let mut spans = Vec::new();
    for tab in Tab::ALL {
        let style = if tab == active {
            Style::default()
                .fg(Color::Black)
                .bg(Color::Cyan)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::Gray)
        };
        spans.push(Span::styled(format!(" {} ", tab.label()), style));
        spans.push(Span::raw(" "));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn render_content(frame: &mut Frame, area: Rect, app: &App) {
    match app.active_tab {
        Tab::Home => home::render(frame, area, app),
        other => render_placeholder(frame, area, other),
    }
}

fn render_placeholder(frame: &mut Frame, area: Rect, tab: Tab) {
    let para = Paragraph::new(format!("{} — coming in a later phase", tab.label()))
        .style(Style::default().fg(Color::DarkGray))
        .alignment(Alignment::Center);
    frame.render_widget(para, area);
}
