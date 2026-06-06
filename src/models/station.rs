//! The [`Station`] model: a radio station as returned by the Radio Browser API,
//! plus the computed helpers the UI relies on.

use serde::Deserialize;

/// A radio station. Field names mirror the Radio Browser JSON schema.
///
/// `#[serde(default)]` makes deserialization resilient to fields the API omits;
/// optional URL/text fields frequently arrive as empty strings, which the helper
/// methods normalize to `None`/fallbacks.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "snake_case")]
pub struct Station {
    pub stationuuid: String,
    pub name: String,
    pub url: String,
    pub url_resolved: Option<String>,
    pub homepage: Option<String>,
    pub favicon: Option<String>,
    pub tags: Option<String>,
    pub country: Option<String>,
    pub countrycode: Option<String>,
    pub state: Option<String>,
    pub language: Option<String>,
    pub languagecodes: Option<String>,
    pub codec: Option<String>,
    pub bitrate: Option<u32>,
    pub hls: Option<u8>,
    pub votes: Option<i32>,
    pub clickcount: Option<i32>,
    pub clicktrend: Option<i32>,
    pub lastcheckok: Option<u8>,
    pub lastcheckoktime_iso8601: Option<String>,
    pub geo_lat: Option<f64>,
    pub geo_long: Option<f64>,
}

impl Station {
    /// Best stream URL: the auto-resolved one when present and non-empty,
    /// otherwise the raw submitted URL. `None` when neither is usable.
    pub fn stream_url(&self) -> Option<&str> {
        if let Some(resolved) = self.url_resolved.as_deref() {
            if !resolved.is_empty() {
                return Some(resolved);
            }
        }
        if self.url.is_empty() {
            None
        } else {
            Some(&self.url)
        }
    }

    /// Favicon URL upgraded to HTTPS (many image clients enforce HTTPS).
    /// `None` when missing or empty.
    pub fn favicon_https(&self) -> Option<String> {
        let favicon = self.favicon.as_deref()?;
        if favicon.is_empty() {
            return None;
        }
        match favicon.strip_prefix("http://") {
            Some(rest) => Some(format!("https://{rest}")),
            None => Some(favicon.to_string()),
        }
    }

    /// Homepage URL, or `None` when missing or empty.
    pub fn homepage(&self) -> Option<&str> {
        self.homepage.as_deref().filter(|h| !h.is_empty())
    }

    /// Tags split on commas, trimmed, with empties dropped.
    pub fn tag_list(&self) -> Vec<&str> {
        self.tags
            .as_deref()
            .map(|tags| {
                tags.split(',')
                    .map(str::trim)
                    .filter(|t| !t.is_empty())
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Bitrate label such as `"128k"`, or `"—"` when zero/missing.
    pub fn bitrate_label(&self) -> String {
        match self.bitrate {
            Some(b) if b > 0 => format!("{b}k"),
            _ => "—".to_string(),
        }
    }

    /// Whether the station passed its last health check.
    pub fn is_online(&self) -> bool {
        self.lastcheckok == Some(1)
    }

    /// Flag emoji from the ISO 3166-1 alpha-2 country code (regional indicator
    /// symbols), or `None` when the code is not exactly two ASCII letters.
    pub fn flag_emoji(&self) -> Option<String> {
        let code = self.countrycode.as_deref()?.trim();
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

    fn station_json(extra: &str) -> Station {
        serde_json::from_str(&format!("{{{extra}}}")).unwrap()
    }

    #[test]
    fn deserializes_with_missing_fields() {
        let s = station_json(r#""name":"Jazz FM""#);
        assert_eq!(s.name, "Jazz FM");
        assert_eq!(s.url, "");
        assert_eq!(s.bitrate, None);
    }

    #[test]
    fn stream_url_prefers_resolved() {
        let s = station_json(r#""url":"http://raw","url_resolved":"http://resolved""#);
        assert_eq!(s.stream_url(), Some("http://resolved"));
    }

    #[test]
    fn stream_url_falls_back_to_raw_when_resolved_empty() {
        let s = station_json(r#""url":"http://raw","url_resolved":"""#);
        assert_eq!(s.stream_url(), Some("http://raw"));
    }

    #[test]
    fn stream_url_none_when_both_empty() {
        let s = station_json(r#""url":"","url_resolved":"""#);
        assert_eq!(s.stream_url(), None);
    }

    #[test]
    fn favicon_upgraded_to_https() {
        let s = station_json(r#""favicon":"http://example.com/a.png""#);
        assert_eq!(
            s.favicon_https().as_deref(),
            Some("https://example.com/a.png")
        );
    }

    #[test]
    fn favicon_https_left_alone() {
        let s = station_json(r#""favicon":"https://example.com/a.png""#);
        assert_eq!(
            s.favicon_https().as_deref(),
            Some("https://example.com/a.png")
        );
    }

    #[test]
    fn favicon_empty_is_none() {
        let s = station_json(r#""favicon":"""#);
        assert_eq!(s.favicon_https(), None);
        let s = station_json(r#""name":"x""#);
        assert_eq!(s.favicon_https(), None);
    }

    #[test]
    fn tag_list_splits_trims_drops_empties() {
        let s = station_json(r#""tags":" rock , jazz ,, classic ""#);
        assert_eq!(s.tag_list(), vec!["rock", "jazz", "classic"]);
    }

    #[test]
    fn tag_list_empty_when_missing() {
        let s = station_json(r#""name":"x""#);
        assert!(s.tag_list().is_empty());
    }

    #[test]
    fn bitrate_label_formats_and_dashes() {
        assert_eq!(station_json(r#""bitrate":128"#).bitrate_label(), "128k");
        assert_eq!(station_json(r#""bitrate":0"#).bitrate_label(), "—");
        assert_eq!(station_json(r#""name":"x""#).bitrate_label(), "—");
    }

    #[test]
    fn is_online_only_when_lastcheckok_one() {
        assert!(station_json(r#""lastcheckok":1"#).is_online());
        assert!(!station_json(r#""lastcheckok":0"#).is_online());
        assert!(!station_json(r#""name":"x""#).is_online());
    }

    #[test]
    fn flag_emoji_from_country_code() {
        assert_eq!(
            station_json(r#""countrycode":"AR""#)
                .flag_emoji()
                .as_deref(),
            Some("🇦🇷")
        );
        assert_eq!(
            station_json(r#""countrycode":"us""#)
                .flag_emoji()
                .as_deref(),
            Some("🇺🇸")
        );
    }

    #[test]
    fn flag_emoji_none_for_invalid_code() {
        assert_eq!(station_json(r#""countrycode":"""#).flag_emoji(), None);
        assert_eq!(station_json(r#""countrycode":"USA""#).flag_emoji(), None);
        assert_eq!(station_json(r#""countrycode":"1A""#).flag_emoji(), None);
        assert_eq!(station_json(r#""name":"x""#).flag_emoji(), None);
    }
}
