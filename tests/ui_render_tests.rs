//! Render the UI into a ratatui `TestBackend` and assert on the resulting text,
//! locking in the Home screen's loading/error/loaded/empty states, the tab bar,
//! and the mini player. No terminal or network required.

use libreradio_tui::app::App;
use libreradio_tui::events::AppEvent;
use libreradio_tui::models::{AppError, Station};
use ratatui::Terminal;
use ratatui::backend::TestBackend;

/// Render `app` at the given size and flatten the buffer to a newline-joined
/// string for substring assertions.
fn render(app: &App, width: u16, height: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal
        .draw(|frame| libreradio_tui::ui::render(frame, app))
        .unwrap();

    let buffer = terminal.backend().buffer();
    let area = buffer.area;
    let mut out = String::new();
    for y in 0..area.height {
        for x in 0..area.width {
            out.push_str(buffer[(x, y)].symbol());
        }
        out.push('\n');
    }
    out
}

fn station(name: &str) -> Station {
    Station {
        name: name.to_string(),
        codec: Some("MP3".to_string()),
        bitrate: Some(128),
        countrycode: Some("AR".to_string()),
        tags: Some("rock".to_string()),
        ..Default::default()
    }
}

#[test]
fn loading_state_renders_tab_bar_and_placeholder() {
    let app = App::new(); // starts in HomeState::Loading
    let screen = render(&app, 80, 24);

    assert!(screen.contains("1:Home"), "tab bar missing Home:\n{screen}");
    assert!(
        screen.contains("5:Recent"),
        "tab bar missing Recent:\n{screen}"
    );
    assert!(
        screen.contains("Loading top stations"),
        "missing loading text:\n{screen}"
    );
    assert!(
        screen.contains("No station playing"),
        "missing mini player:\n{screen}"
    );
}

#[test]
fn error_state_shows_message_hint_and_retry() {
    let mut app = App::new();
    app.set_home_result(Err(AppError::NetworkUnavailable));
    let screen = render(&app, 80, 24);

    assert!(
        screen.contains("No internet connection"),
        "missing error:\n{screen}"
    );
    assert!(
        screen.contains("Check your internet connection"),
        "missing recovery hint:\n{screen}"
    );
    assert!(
        screen.contains("Press r to retry"),
        "missing retry hint:\n{screen}"
    );
}

#[test]
fn loaded_state_lists_stations() {
    let mut app = App::new();
    app.set_home_result(Ok(vec![station("Radio Uno"), station("Jazz Dos")]));
    let screen = render(&app, 80, 24);

    assert!(
        screen.contains("Radio Uno"),
        "missing station name:\n{screen}"
    );
    assert!(
        screen.contains("Jazz Dos"),
        "missing station name:\n{screen}"
    );
    assert!(screen.contains("128k"), "missing bitrate badge:\n{screen}");
    // The first row is selected by default.
    assert!(screen.contains('▸'), "missing selection marker:\n{screen}");
}

#[test]
fn empty_loaded_state_shows_empty_message() {
    let mut app = App::new();
    app.set_home_result(Ok(vec![]));
    let screen = render(&app, 80, 24);

    assert!(
        screen.contains("No stations found"),
        "missing empty state:\n{screen}"
    );
}

#[test]
fn non_home_tab_shows_placeholder() {
    let mut app = App::new();
    app.handle_event(AppEvent::SelectTab(1)); // Search
    let screen = render(&app, 80, 24);

    assert!(
        screen.contains("2:Search"),
        "tab bar missing Search:\n{screen}"
    );
    assert!(
        screen.contains("coming in a later phase"),
        "missing placeholder:\n{screen}"
    );
}
