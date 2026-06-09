//! LibreRadio TUI library crate.
//!
//! The binary (`main.rs`) is a thin shell around these modules; exposing them as
//! a library also lets the integration tests in `tests/` exercise the services.

pub mod app;
pub mod events;
pub mod models;
pub mod services;
pub mod ui;
