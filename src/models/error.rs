//! Typed application errors.
//!
//! Service-layer code returns [`AppError`]; the app level ([`anyhow`]) wraps it.
//! Each variant's `Display` string matches the user-facing message in `SPEC.md`'s
//! error table, and [`AppError::recovery_hint`] returns the matching recovery hint.

/// Errors surfaced by services (network, decoding, playback).
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    /// No usable network connection (transport-level failure).
    #[error("No internet connection")]
    NetworkUnavailable,

    /// Server discovery could not produce any usable server.
    #[error("Could not discover radio servers")]
    ServerDiscoveryFailed,

    /// The server responded with a non-success HTTP status.
    #[error("Server error ({0})")]
    ServerError(u16),

    /// The response body could not be parsed as the expected JSON.
    #[error("Failed to read server response")]
    DecodingFailed(#[from] serde_json::Error),

    /// A station's stream URL was empty or malformed.
    #[error("Invalid stream URL")]
    StreamUrlInvalid,

    /// Audio playback failed (used from Phase 2 onward).
    #[error("Playback failed: {0}")]
    PlaybackFailed(String),

    /// No servers are available to query.
    #[error("No servers available")]
    NoServersAvailable,
}

impl AppError {
    /// Short recovery hint shown beneath the error message (per `SPEC.md`).
    pub fn recovery_hint(&self) -> &'static str {
        match self {
            AppError::NetworkUnavailable => "Check your internet connection",
            AppError::ServerDiscoveryFailed => "Service may be temporarily unavailable",
            AppError::ServerError(_) => "Try again",
            AppError::DecodingFailed(_) => "Server returned unexpected response",
            AppError::StreamUrlInvalid => "Try a different station",
            AppError::PlaybackFailed(_) => "Try playing again",
            AppError::NoServersAvailable => "Service may be temporarily unavailable",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_strings_match_spec() {
        assert_eq!(
            AppError::NetworkUnavailable.to_string(),
            "No internet connection"
        );
        assert_eq!(
            AppError::ServerDiscoveryFailed.to_string(),
            "Could not discover radio servers"
        );
        assert_eq!(AppError::ServerError(503).to_string(), "Server error (503)");
        assert_eq!(AppError::StreamUrlInvalid.to_string(), "Invalid stream URL");
        assert_eq!(
            AppError::NoServersAvailable.to_string(),
            "No servers available"
        );
    }

    #[test]
    fn decoding_failed_converts_from_serde_json() {
        let err: AppError = serde_json::from_str::<i32>("not json").unwrap_err().into();
        assert!(matches!(err, AppError::DecodingFailed(_)));
        assert_eq!(err.to_string(), "Failed to read server response");
        assert_eq!(err.recovery_hint(), "Server returned unexpected response");
    }
}
