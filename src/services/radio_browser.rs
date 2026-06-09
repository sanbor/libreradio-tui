//! Radio Browser API client.
//!
//! Servers are discovered dynamically via the official `GET /json/servers`
//! endpoint, cached for 24h, and rotated round-robin on failure. Fetch methods
//! take `&self` and use an [`AtomicUsize`] rotation index so concurrent calls
//! (Phase 3+) never serialize on a lock or hold one across `.await`.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::models::{AppError, Station};

const USER_AGENT: &str = "LibreRadio-TUI/1.0 (https://github.com/sanbor/libreradio-tui)";
const DISCOVERY_URL: &str = "https://all.api.radio-browser.info/json/servers";
const FALLBACK_SERVER: &str = "https://de1.api.radio-browser.info";
const CACHE_TTL_SECS: u64 = 24 * 60 * 60;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);

/// One entry from `GET /json/servers`. Only the hostname is needed.
#[derive(Deserialize)]
struct ServerEntry {
    name: String,
}

/// On-disk server cache (`{data_dir}/servers.json`).
#[derive(Serialize, Deserialize)]
struct CachedServers {
    fetched_at: u64,
    servers: Vec<String>,
}

/// Async client for the Radio Browser API.
pub struct RadioBrowserService {
    client: reqwest::Client,
    /// Base URLs, e.g. `https://de1.api.radio-browser.info`. Never empty.
    servers: Vec<String>,
    /// Round-robin rotation index (interior mutability → `&self` methods).
    current: AtomicUsize,
}

impl RadioBrowserService {
    /// Build a client and discover servers (network → cache → fallback).
    pub async fn new() -> Result<Self, AppError> {
        let client = build_client()?;
        let servers =
            resolve_servers(&client, DISCOVERY_URL, default_cache_path().as_deref()).await;
        Ok(Self {
            client,
            servers,
            current: AtomicUsize::new(0),
        })
    }

    /// Construct directly from a server list (tests; no network, no cache).
    #[doc(hidden)]
    pub fn with_servers(servers: Vec<String>) -> Self {
        Self {
            client: build_client().expect("failed to build reqwest client"),
            servers,
            current: AtomicUsize::new(0),
        }
    }

    /// The discovered/active server base URLs.
    pub fn servers(&self) -> &[String] {
        &self.servers
    }

    /// Most-clicked stations in the last 24h.
    pub async fn fetch_top_by_clicks(&self, limit: usize) -> Result<Vec<Station>, AppError> {
        let limit = limit.to_string();
        self.request(
            "/json/stations/topclick",
            &[("limit", limit.as_str()), ("hidebroken", "true")],
        )
        .await
    }

    /// Issue a GET against the current server; on failure rotate and retry once
    /// (SPEC: "rotate to the next discovered server and retry once").
    async fn request<T: DeserializeOwned>(
        &self,
        path: &str,
        params: &[(&str, &str)],
    ) -> Result<T, AppError> {
        if self.servers.is_empty() {
            return Err(AppError::NoServersAvailable);
        }
        // One initial attempt plus one retry on the rotated-to server.
        let mut last_err = AppError::NoServersAvailable;
        for _ in 0..2 {
            let idx = self.current.load(Ordering::Relaxed) % self.servers.len();
            let url = format!("{}{}", self.servers[idx], path);
            match self.client.get(&url).query(params).send().await {
                Ok(resp) => {
                    let status = resp.status();
                    if !status.is_success() {
                        last_err = AppError::ServerError(status.as_u16());
                        self.rotate();
                        continue;
                    }
                    let body = resp
                        .text()
                        .await
                        .map_err(|_| AppError::NetworkUnavailable)?;
                    return serde_json::from_str(&body).map_err(AppError::from);
                }
                Err(_) => {
                    last_err = AppError::NetworkUnavailable;
                    self.rotate();
                    continue;
                }
            }
        }
        Err(last_err)
    }

    /// Advance the round-robin index by one.
    fn rotate(&self) {
        self.current.fetch_add(1, Ordering::Relaxed);
    }
}

/// Resolve the server list: try network discovery, then a fresh cache, then the
/// hardcoded fallback. Always returns a non-empty list.
async fn resolve_servers(
    client: &reqwest::Client,
    discovery_url: &str,
    cache_path: Option<&Path>,
) -> Vec<String> {
    match discover_from_network(client, discovery_url).await {
        Ok(servers) => {
            if let Some(path) = cache_path {
                save_cache(path, &servers);
            }
            servers
        }
        Err(_) => cache_path
            .and_then(load_cache)
            .unwrap_or_else(|| vec![FALLBACK_SERVER.to_string()]),
    }
}

/// Query the discovery endpoint and return shuffled, de-duplicated base URLs.
async fn discover_from_network(
    client: &reqwest::Client,
    discovery_url: &str,
) -> Result<Vec<String>, AppError> {
    let resp = client
        .get(discovery_url)
        .send()
        .await
        .map_err(|_| AppError::ServerDiscoveryFailed)?;
    if !resp.status().is_success() {
        return Err(AppError::ServerDiscoveryFailed);
    }
    let body = resp
        .text()
        .await
        .map_err(|_| AppError::ServerDiscoveryFailed)?;
    let entries: Vec<ServerEntry> =
        serde_json::from_str(&body).map_err(|_| AppError::ServerDiscoveryFailed)?;

    let mut seen = HashSet::new();
    let mut servers = Vec::new();
    for entry in entries {
        let name = entry.name.trim();
        if name.is_empty() {
            continue;
        }
        let base = format!("https://{name}");
        if seen.insert(base.clone()) {
            servers.push(base);
        }
    }
    if servers.is_empty() {
        return Err(AppError::ServerDiscoveryFailed);
    }
    shuffle(&mut servers);
    Ok(servers)
}

fn build_client() -> Result<reqwest::Client, AppError> {
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(REQUEST_TIMEOUT)
        .build()
        .map_err(|_| AppError::ServerDiscoveryFailed)
}

fn default_cache_path() -> Option<PathBuf> {
    dirs::data_dir().map(|dir| dir.join("libreradio-tui").join("servers.json"))
}

fn load_cache(path: &Path) -> Option<Vec<String>> {
    let bytes = std::fs::read(path).ok()?;
    let cached: CachedServers = serde_json::from_slice(&bytes).ok()?;
    if cached.servers.is_empty() {
        return None;
    }
    if now_secs().saturating_sub(cached.fetched_at) < CACHE_TTL_SECS {
        Some(cached.servers)
    } else {
        None
    }
}

fn save_cache(path: &Path, servers: &[String]) {
    let cached = CachedServers {
        fetched_at: now_secs(),
        servers: servers.to_vec(),
    };
    if let Ok(json) = serde_json::to_vec_pretty(&cached) {
        write_atomic(path, &json);
    }
}

/// Atomic write: temp file + rename, so a crash never leaves a half-written file.
fn write_atomic(path: &Path, bytes: &[u8]) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, bytes).is_ok() {
        let _ = std::fs::rename(&tmp, path);
    }
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Fisher-Yates shuffle with a std-only xorshift PRNG seeded from the clock.
/// Avoids pulling in the `rand` crate for a load-balancing nicety.
fn shuffle(items: &mut [String]) {
    if items.len() <= 1 {
        return;
    }
    let mut state = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9E37_79B9_7F4A_7C15)
        | 1;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    for i in (1..items.len()).rev() {
        let j = (next() % (i as u64 + 1)) as usize;
        items.swap(i, j);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    const SERVERS_PATH: &str = "/json/servers";

    /// A unique, non-existent temp path for cache tests.
    fn unique_temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("libreradio-test-{tag}-{nanos}"))
    }

    #[test]
    fn shuffle_preserves_elements() {
        let mut items: Vec<String> = (0..20).map(|n| n.to_string()).collect();
        let original = items.clone();
        shuffle(&mut items);
        items.sort();
        let mut sorted_original = original;
        sorted_original.sort();
        assert_eq!(items, sorted_original);
    }

    #[test]
    fn with_servers_exposes_list() {
        let svc = RadioBrowserService::with_servers(vec!["https://example.test".to_string()]);
        assert_eq!(svc.servers(), &["https://example.test".to_string()]);
    }

    // --- Discovery ---------------------------------------------------------

    #[tokio::test]
    async fn discover_dedupes_and_prefixes_https() {
        let mut server = mockito::Server::new_async().await;
        let body = r#"[
            {"name":"de1.api.radio-browser.info","ip":"1.1.1.1"},
            {"name":"de1.api.radio-browser.info","ip":"2.2.2.2"},
            {"name":"nl1.api.radio-browser.info","ip":"3.3.3.3"}
        ]"#;
        let _m = server
            .mock("GET", SERVERS_PATH)
            .with_status(200)
            .with_body(body)
            .create_async()
            .await;

        let client = build_client().unwrap();
        let url = format!("{}{SERVERS_PATH}", server.url());
        let mut servers = discover_from_network(&client, &url).await.unwrap();
        servers.sort();
        assert_eq!(
            servers,
            vec![
                "https://de1.api.radio-browser.info".to_string(),
                "https://nl1.api.radio-browser.info".to_string(),
            ]
        );
    }

    #[tokio::test]
    async fn discover_non_success_is_error() {
        let mut server = mockito::Server::new_async().await;
        let _m = server
            .mock("GET", SERVERS_PATH)
            .with_status(500)
            .create_async()
            .await;
        let client = build_client().unwrap();
        let url = format!("{}{SERVERS_PATH}", server.url());
        assert!(matches!(
            discover_from_network(&client, &url).await,
            Err(AppError::ServerDiscoveryFailed)
        ));
    }

    #[tokio::test]
    async fn discover_empty_list_is_error() {
        let mut server = mockito::Server::new_async().await;
        let _m = server
            .mock("GET", SERVERS_PATH)
            .with_status(200)
            .with_body("[]")
            .create_async()
            .await;
        let client = build_client().unwrap();
        let url = format!("{}{SERVERS_PATH}", server.url());
        assert!(matches!(
            discover_from_network(&client, &url).await,
            Err(AppError::ServerDiscoveryFailed)
        ));
    }

    #[tokio::test]
    async fn discover_bad_json_is_error() {
        let mut server = mockito::Server::new_async().await;
        let _m = server
            .mock("GET", SERVERS_PATH)
            .with_status(200)
            .with_body("not json")
            .create_async()
            .await;
        let client = build_client().unwrap();
        let url = format!("{}{SERVERS_PATH}", server.url());
        assert!(matches!(
            discover_from_network(&client, &url).await,
            Err(AppError::ServerDiscoveryFailed)
        ));
    }

    // --- Cache helpers -----------------------------------------------------

    #[test]
    fn cache_round_trips_within_ttl() {
        let dir = unique_temp_dir("rt");
        let path = dir.join("servers.json");
        let servers = vec!["https://a".to_string(), "https://b".to_string()];
        save_cache(&path, &servers);
        assert!(path.exists());
        assert_eq!(load_cache(&path).expect("fresh cache loads"), servers);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn write_atomic_leaves_no_tmp_file() {
        let dir = unique_temp_dir("atomic");
        let path = dir.join("servers.json");
        write_atomic(&path, b"hello");
        assert_eq!(std::fs::read(&path).unwrap(), b"hello");
        assert!(
            !path.with_extension("json.tmp").exists(),
            "temp file should be renamed away"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn stale_cache_is_ignored() {
        let dir = unique_temp_dir("stale");
        let path = dir.join("servers.json");
        std::fs::create_dir_all(&dir).unwrap();
        let stale = CachedServers {
            fetched_at: now_secs().saturating_sub(CACHE_TTL_SECS + 10),
            servers: vec!["https://a".to_string()],
        };
        std::fs::write(&path, serde_json::to_vec(&stale).unwrap()).unwrap();
        assert!(load_cache(&path).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn empty_cache_is_ignored() {
        let dir = unique_temp_dir("empty");
        let path = dir.join("servers.json");
        std::fs::create_dir_all(&dir).unwrap();
        let empty = CachedServers {
            fetched_at: now_secs(),
            servers: vec![],
        };
        std::fs::write(&path, serde_json::to_vec(&empty).unwrap()).unwrap();
        assert!(load_cache(&path).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_cache_is_none() {
        let path = unique_temp_dir("missing").join("servers.json");
        assert!(load_cache(&path).is_none());
    }

    // --- resolve_servers orchestration -------------------------------------

    #[tokio::test]
    async fn resolve_uses_fresh_cache_on_network_failure() {
        let mut server = mockito::Server::new_async().await;
        let _m = server
            .mock("GET", SERVERS_PATH)
            .with_status(500)
            .create_async()
            .await;
        let dir = unique_temp_dir("resolve-cache");
        let path = dir.join("servers.json");
        save_cache(&path, &["https://cached.example".to_string()]);

        let client = build_client().unwrap();
        let url = format!("{}{SERVERS_PATH}", server.url());
        let servers = resolve_servers(&client, &url, Some(&path)).await;
        assert_eq!(servers, vec!["https://cached.example".to_string()]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn resolve_falls_back_to_default_server() {
        let mut server = mockito::Server::new_async().await;
        let _m = server
            .mock("GET", SERVERS_PATH)
            .with_status(500)
            .create_async()
            .await;
        let client = build_client().unwrap();
        let url = format!("{}{SERVERS_PATH}", server.url());
        let servers = resolve_servers(&client, &url, None).await;
        assert_eq!(servers, vec![FALLBACK_SERVER.to_string()]);
    }

    #[tokio::test]
    async fn resolve_network_success_writes_cache() {
        let mut server = mockito::Server::new_async().await;
        let _m = server
            .mock("GET", SERVERS_PATH)
            .with_status(200)
            .with_body(r#"[{"name":"de1.api.radio-browser.info"}]"#)
            .create_async()
            .await;
        let dir = unique_temp_dir("resolve-write");
        let path = dir.join("servers.json");

        let client = build_client().unwrap();
        let url = format!("{}{SERVERS_PATH}", server.url());
        let servers = resolve_servers(&client, &url, Some(&path)).await;
        assert_eq!(
            servers,
            vec!["https://de1.api.radio-browser.info".to_string()]
        );
        assert_eq!(
            load_cache(&path).expect("cache written"),
            vec!["https://de1.api.radio-browser.info".to_string()]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
