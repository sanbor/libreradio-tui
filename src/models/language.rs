//! The [`Language`] model from `GET /json/languages`.

use serde::Deserialize;

/// A language with its station count (used by the Browse screen in Phase 3).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Language {
    pub name: String,
    /// ISO 639 code, when the API provides one (often empty).
    pub iso_639: Option<String>,
    pub stationcount: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deserializes_language() {
        let l: Language =
            serde_json::from_str(r#"{"name":"english","iso_639":"en","stationcount":42}"#).unwrap();
        assert_eq!(l.name, "english");
        assert_eq!(l.iso_639.as_deref(), Some("en"));
        assert_eq!(l.stationcount, 42);
    }

    #[test]
    fn deserializes_language_without_iso() {
        let l: Language = serde_json::from_str(r#"{"name":"klingon","stationcount":1}"#).unwrap();
        assert_eq!(l.iso_639, None);
    }
}
