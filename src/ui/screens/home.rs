//! The Home screen. Phase 1 shows a single flat, scrollable list of the
//! top-clicked stations (carousels and extra sections arrive in Phase 7).

use ratatui::Frame;
use ratatui::layout::{Alignment, Rect};
use ratatui::style::{Color, Style};
use ratatui::text::Line;
use ratatui::widgets::{Block, Borders, Paragraph};

use crate::app::{App, HomeState};
use crate::models::{AppError, Station};
use crate::ui::components::station_row::{self, ROW_HEIGHT};

/// Render the Home screen into `area`.
pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    let block = Block::default()
        .title(" Top Stations ")
        .borders(Borders::ALL);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    match &app.home {
        HomeState::Loading => message(frame, inner, "Loading top stations…", Color::Yellow),
        HomeState::Error(error) => render_error(frame, inner, error),
        HomeState::Loaded(stations) if stations.is_empty() => {
            message(frame, inner, "No stations found", Color::DarkGray)
        }
        HomeState::Loaded(stations) => render_list(frame, inner, stations, app.selected),
    }
}

fn render_list(frame: &mut Frame, area: Rect, stations: &[Station], selected: usize) {
    let visible = (area.height / ROW_HEIGHT) as usize;
    if visible == 0 {
        return;
    }
    // Scroll so the selected row stays in view (bottom-anchored once it scrolls).
    let offset = if selected >= visible {
        selected + 1 - visible
    } else {
        0
    };

    for (row, idx) in (offset..stations.len()).take(visible).enumerate() {
        let row_area = Rect {
            x: area.x,
            y: area.y + row as u16 * ROW_HEIGHT,
            width: area.width,
            height: ROW_HEIGHT,
        };
        station_row::render(frame, row_area, &stations[idx], idx == selected);
    }
}

fn render_error(frame: &mut Frame, area: Rect, error: &AppError) {
    let lines = vec![
        Line::styled(error.to_string(), Style::default().fg(Color::Red)),
        Line::styled(error.recovery_hint(), Style::default().fg(Color::DarkGray)),
        Line::styled("Press r to retry", Style::default().fg(Color::Gray)),
    ];
    let para = Paragraph::new(lines).alignment(Alignment::Center);
    frame.render_widget(para, vcentered(area, 3));
}

fn message(frame: &mut Frame, area: Rect, text: &str, color: Color) {
    let para = Paragraph::new(text)
        .style(Style::default().fg(color))
        .alignment(Alignment::Center);
    frame.render_widget(para, vcentered(area, 1));
}

/// A sub-rect of `area` with the given height, vertically centered.
fn vcentered(area: Rect, height: u16) -> Rect {
    let h = height.min(area.height);
    Rect {
        x: area.x,
        y: area.y + area.height.saturating_sub(h) / 2,
        width: area.width,
        height: h,
    }
}
