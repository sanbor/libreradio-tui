//! Data models: serde structs mirroring the Radio Browser API plus computed
//! helpers, and the typed [`AppError`].

pub mod country;
pub mod error;
pub mod language;
pub mod station;
pub mod tag;

pub use country::Country;
pub use error::AppError;
pub use language::Language;
pub use station::Station;
pub use tag::Tag;
