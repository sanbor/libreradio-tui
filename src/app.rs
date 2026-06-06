//! Central application state and the event-dispatch logic.
//!
//! A single [`App`] struct holds all UI state; the render loop and event loop
//! both operate on it. [`App::handle_event`] is the one place state transitions
//! happen, which keeps behavior testable without a terminal.

use crate::events::AppEvent;
use crate::models::{AppError, Station};

/// Number of rows a Page Up/Down jumps.
const PAGE_JUMP: usize = 10;

/// The five top-level tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Home,
    Search,
    Browse,
    Favorites,
    Recent,
}

impl Tab {
    /// All tabs in display order.
    pub const ALL: [Tab; 5] = [
        Tab::Home,
        Tab::Search,
        Tab::Browse,
        Tab::Favorites,
        Tab::Recent,
    ];

    /// Tab-bar label, e.g. `"1:Home"`.
    pub fn label(self) -> &'static str {
        match self {
            Tab::Home => "1:Home",
            Tab::Search => "2:Search",
            Tab::Browse => "3:Browse",
            Tab::Favorites => "4:Favorites",
            Tab::Recent => "5:Recent",
        }
    }

    /// Map a zero-based index to a tab.
    pub fn from_index(index: usize) -> Option<Tab> {
        Tab::ALL.get(index).copied()
    }
}

/// Loading lifecycle of the Home screen's top-stations list.
#[derive(Debug)]
pub enum HomeState {
    /// Fetch in flight.
    Loading,
    /// Fetch succeeded.
    Loaded(Vec<Station>),
    /// Fetch failed.
    Error(AppError),
}

/// All mutable UI state.
pub struct App {
    pub active_tab: Tab,
    pub home: HomeState,
    /// Index of the highlighted row in the Home list.
    pub selected: usize,
    pub should_quit: bool,
    /// Set when a retry was requested; the main loop consumes it to re-fetch.
    pending_fetch: bool,
}

impl App {
    /// Construct the initial state (Home tab, top stations loading).
    pub fn new() -> Self {
        Self {
            active_tab: Tab::Home,
            home: HomeState::Loading,
            selected: 0,
            should_quit: false,
            pending_fetch: false,
        }
    }

    /// Apply a semantic event, mutating state.
    pub fn handle_event(&mut self, event: AppEvent) {
        match event {
            AppEvent::Quit => self.should_quit = true,
            AppEvent::SelectTab(index) => {
                if let Some(tab) = Tab::from_index(index) {
                    self.active_tab = tab;
                }
            }
            AppEvent::Up => self.move_up(1),
            AppEvent::Down => self.move_down(1),
            AppEvent::PageUp => self.move_up(PAGE_JUMP),
            AppEvent::PageDown => self.move_down(PAGE_JUMP),
            // Playback (Confirm) and overlays (Back) arrive in later phases.
            AppEvent::Confirm | AppEvent::Back => {}
            AppEvent::Retry => self.retry_home(),
        }
    }

    /// Number of selectable rows on the active screen.
    fn list_len(&self) -> usize {
        match self.active_tab {
            Tab::Home => match &self.home {
                HomeState::Loaded(stations) => stations.len(),
                _ => 0,
            },
            // Other tabs have no selectable content yet.
            _ => 0,
        }
    }

    fn move_up(&mut self, n: usize) {
        self.selected = self.selected.saturating_sub(n);
    }

    fn move_down(&mut self, n: usize) {
        let len = self.list_len();
        if len > 0 {
            self.selected = (self.selected + n).min(len - 1);
        }
    }

    fn retry_home(&mut self) {
        if matches!(self.home, HomeState::Error(_)) {
            self.home = HomeState::Loading;
            self.pending_fetch = true;
        }
    }

    /// Store the result of a top-stations fetch.
    pub fn set_home_result(&mut self, result: Result<Vec<Station>, AppError>) {
        self.selected = 0;
        self.home = match result {
            Ok(stations) => HomeState::Loaded(stations),
            Err(error) => HomeState::Error(error),
        };
    }

    /// Returns `true` once when a re-fetch is pending, clearing the flag.
    pub fn take_pending_fetch(&mut self) -> bool {
        std::mem::take(&mut self.pending_fetch)
    }

    /// The currently highlighted station, if any.
    pub fn selected_station(&self) -> Option<&Station> {
        match &self.home {
            HomeState::Loaded(stations) => stations.get(self.selected),
            _ => None,
        }
    }
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn station(name: &str) -> Station {
        Station {
            name: name.to_string(),
            ..Default::default()
        }
    }

    #[test]
    fn select_tab_switches() {
        let mut app = App::new();
        app.handle_event(AppEvent::SelectTab(2));
        assert_eq!(app.active_tab, Tab::Browse);
        // Out-of-range index is ignored.
        app.handle_event(AppEvent::SelectTab(9));
        assert_eq!(app.active_tab, Tab::Browse);
    }

    #[test]
    fn navigation_clamps_to_bounds() {
        let mut app = App::new();
        app.set_home_result(Ok(vec![station("a"), station("b"), station("c")]));
        assert_eq!(app.selected, 0);

        app.handle_event(AppEvent::Up); // saturates at 0
        assert_eq!(app.selected, 0);

        app.handle_event(AppEvent::Down);
        app.handle_event(AppEvent::Down);
        assert_eq!(app.selected, 2);

        app.handle_event(AppEvent::Down); // clamps at last
        assert_eq!(app.selected, 2);

        app.handle_event(AppEvent::PageUp); // jumps to top
        assert_eq!(app.selected, 0);
    }

    #[test]
    fn navigation_noop_while_loading() {
        let mut app = App::new();
        app.handle_event(AppEvent::Down);
        assert_eq!(app.selected, 0);
    }

    #[test]
    fn retry_only_from_error_state() {
        let mut app = App::new();
        // Loading → retry does nothing.
        app.handle_event(AppEvent::Retry);
        assert!(!app.take_pending_fetch());

        app.set_home_result(Err(AppError::NetworkUnavailable));
        app.handle_event(AppEvent::Retry);
        assert!(matches!(app.home, HomeState::Loading));
        assert!(app.take_pending_fetch());
        // Flag is consumed.
        assert!(!app.take_pending_fetch());
    }

    #[test]
    fn set_home_result_resets_selection() {
        let mut app = App::new();
        app.set_home_result(Ok(vec![station("a"), station("b")]));
        app.handle_event(AppEvent::Down);
        assert_eq!(app.selected, 1);
        app.set_home_result(Ok(vec![station("x")]));
        assert_eq!(app.selected, 0);
        assert!(app.selected_station().is_some());
    }

    #[test]
    fn quit_sets_flag() {
        let mut app = App::new();
        assert!(!app.should_quit);
        app.handle_event(AppEvent::Quit);
        assert!(app.should_quit);
    }
}
