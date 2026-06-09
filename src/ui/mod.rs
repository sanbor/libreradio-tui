//! The ratatui rendering layer: root layout, screens, and reusable components.

pub mod components;
pub mod layout;
pub mod screens;

use ratatui::Frame;

use crate::app::App;

/// Render the whole UI for the current frame.
pub fn render(frame: &mut Frame, app: &App) {
    layout::render(frame, app);
}
