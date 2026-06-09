//! Input events: the semantic [`AppEvent`] enum and the crossterm key mapping.
//!
//! Keeping key→intent translation here means [`crate::app::App`] never touches
//! raw crossterm types, which keeps it trivially unit-testable.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

/// A semantic action derived from user input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppEvent {
    /// Quit the application.
    Quit,
    /// Switch to the tab at this zero-based index (`0`–`4`).
    SelectTab(usize),
    /// Move the selection up one row.
    Up,
    /// Move the selection down one row.
    Down,
    /// Scroll up one page.
    PageUp,
    /// Scroll down one page.
    PageDown,
    /// Confirm / play the selected item.
    Confirm,
    /// Go back / dismiss an overlay.
    Back,
    /// Retry the current screen's failed load.
    Retry,
}

/// Translate a crossterm key event into an [`AppEvent`], or `None` if unbound.
pub fn map_key(key: KeyEvent) -> Option<AppEvent> {
    // Windows reports key Release/Repeat too; only act on the initial press.
    if key.kind == KeyEventKind::Release {
        return None;
    }

    // Ctrl+C always quits (raw mode swallows the SIGINT).
    if key.modifiers.contains(KeyModifiers::CONTROL) && matches!(key.code, KeyCode::Char('c')) {
        return Some(AppEvent::Quit);
    }

    match key.code {
        KeyCode::Char('q') => Some(AppEvent::Quit),
        KeyCode::Char('1') => Some(AppEvent::SelectTab(0)),
        KeyCode::Char('2') => Some(AppEvent::SelectTab(1)),
        KeyCode::Char('3') => Some(AppEvent::SelectTab(2)),
        KeyCode::Char('4') => Some(AppEvent::SelectTab(3)),
        KeyCode::Char('5') => Some(AppEvent::SelectTab(4)),
        KeyCode::Up | KeyCode::Char('k') => Some(AppEvent::Up),
        KeyCode::Down | KeyCode::Char('j') => Some(AppEvent::Down),
        KeyCode::PageUp => Some(AppEvent::PageUp),
        KeyCode::PageDown => Some(AppEvent::PageDown),
        KeyCode::Enter => Some(AppEvent::Confirm),
        KeyCode::Esc => Some(AppEvent::Back),
        KeyCode::Char('r') => Some(AppEvent::Retry),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    #[test]
    fn maps_basic_keys() {
        assert_eq!(map_key(press(KeyCode::Char('q'))), Some(AppEvent::Quit));
        assert_eq!(
            map_key(press(KeyCode::Char('3'))),
            Some(AppEvent::SelectTab(2))
        );
        assert_eq!(map_key(press(KeyCode::Up)), Some(AppEvent::Up));
        assert_eq!(map_key(press(KeyCode::Char('k'))), Some(AppEvent::Up));
        assert_eq!(map_key(press(KeyCode::Char('j'))), Some(AppEvent::Down));
        assert_eq!(map_key(press(KeyCode::Enter)), Some(AppEvent::Confirm));
        assert_eq!(map_key(press(KeyCode::Esc)), Some(AppEvent::Back));
        assert_eq!(map_key(press(KeyCode::Char('r'))), Some(AppEvent::Retry));
    }

    #[test]
    fn ctrl_c_quits() {
        let key = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
        assert_eq!(map_key(key), Some(AppEvent::Quit));
    }

    #[test]
    fn unbound_key_is_none() {
        assert_eq!(map_key(press(KeyCode::Char('z'))), None);
    }

    #[test]
    fn release_is_ignored() {
        let mut key = press(KeyCode::Char('q'));
        key.kind = KeyEventKind::Release;
        assert_eq!(map_key(key), None);
    }
}
