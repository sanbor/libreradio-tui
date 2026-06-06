//! The [`Tag`] model from `GET /json/tags`.

use serde::Deserialize;

/// A genre tag with its station count (used by the Browse screen in Phase 3).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Tag {
    pub name: String,
    pub stationcount: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deserializes_tag() {
        let t: Tag = serde_json::from_str(r#"{"name":"jazz","stationcount":987}"#).unwrap();
        assert_eq!(t.name, "jazz");
        assert_eq!(t.stationcount, 987);
    }
}
