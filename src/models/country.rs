//! The [`Country`] model from `GET /json/countries`.

use serde::Deserialize;

/// A country with its station count (used by the Browse screen in Phase 3).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Country {
    pub name: String,
    /// ISO 3166-1 alpha-2 code.
    pub iso_3166_1: String,
    pub stationcount: u32,
}

impl Country {
    /// Flag emoji from the ISO code, or `None` when it is not two ASCII letters.
    pub fn flag_emoji(&self) -> Option<String> {
        let code = self.iso_3166_1.trim();
        if code.len() != 2 || !code.chars().all(|c| c.is_ascii_alphabetic()) {
            return None;
        }
        let mut flag = String::with_capacity(8);
        for c in code.chars() {
            let offset = c.to_ascii_uppercase() as u32 - 'A' as u32;
            flag.push(char::from_u32(0x1F1E6 + offset)?);
        }
        Some(flag)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deserializes_country() {
        let c: Country =
            serde_json::from_str(r#"{"name":"Argentina","iso_3166_1":"AR","stationcount":1234}"#)
                .unwrap();
        assert_eq!(c.name, "Argentina");
        assert_eq!(c.iso_3166_1, "AR");
        assert_eq!(c.stationcount, 1234);
        assert_eq!(c.flag_emoji().as_deref(), Some("🇦🇷"));
    }
}
