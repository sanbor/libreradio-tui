# LibreRadio TUI — Architecture & Implementation Plan

## Project Overview

**LibreRadio TUI** is a cross-platform terminal UI internet radio player using the [Radio Browser](https://www.radio-browser.info/) community database. It is the TUI counterpart to [LibreRadio iOS](https://github.com/sanbor/libreradio).

- **Platform:** Linux, macOS, Windows
- **Language:** Rust (edition 2024, MSRV 1.85)
- **TUI framework:** ratatui + crossterm
- **Audio:** rodio (cross-platform: ALSA on Linux, CoreAudio on macOS, WASAPI on Windows)
- **Async runtime:** tokio
- **Persistence:** JSON files in platform data directory
- **License:** GPL-3.0

---

## Tech Stack

| Concern | Crate | Version | Notes |
|---|---|---|---|
| TUI framework | `ratatui` | 0.29 | Widget system, layout engine |
| Terminal backend | `crossterm` | 0.29 | Cross-platform input/output |
| Async runtime | `tokio` | 1 (full) | Non-blocking HTTP + audio control |
| HTTP client | `reqwest` | 0.12 | `json` + `stream` features |
| Serialization | `serde` + `serde_json` | 1 | Derive macros + JSON |
| Audio | `rodio` | 0.20 | Cross-platform; MP3/AAC via symphonia |
| Station logos | `ratatui-image` | 4 | Kitty/iTerm2/Sixel/fallback |
| Image decode | `image` | 0.25 | For ratatui-image pixel rendering |
| Disk cache hash | `sha2` | 0.10 | SHA-256 filename for favicon disk cache |
| Platform dirs | `dirs` | 5 | Data/cache dirs per OS |
| Error handling | `anyhow` + `thiserror` | 1/2 | anyhow at app level, thiserror for typed errors |
| Logging | `tracing` + `tracing-subscriber` | 0.1 | File-based logging (terminal is the UI) |

Platform-specific audio dev requirements:
- **Linux:** `libasound2-dev` (ALSA headers)
- **macOS/Windows:** no extra deps

---

## Radio Browser API Reference

### Server Discovery

Clients **must** discover servers dynamically:

1. **DNS A/AAAA:** Resolve `all.api.radio-browser.info`, then reverse-DNS each IP
2. **Fallback:** `de1.api.radio-browser.info`

Best practice: randomize server list, pick first, rotate on failure. Cache with 24h TTL in `{data_dir}/servers.json`.

### General Rules

- **No authentication.** No API keys.
- **User-Agent** header: `LibreRadio-TUI/1.0 (https://github.com/sanbor/libreradio-tui)`
- **HTTPS** preferred. All endpoints accept GET and POST.
- **Default limit is 100,000** — always set `limit` explicitly.

### Station Schema (key fields)

| Field | Type | Description |
|---|---|---|
| `stationuuid` | UUID string | Globally unique station ID |
| `name` | string | Station name |
| `url` | URL string | User-submitted stream URL |
| `url_resolved` | URL string | Auto-resolved direct stream URL (prefer this) |
| `homepage` | URL string | Station website |
| `favicon` | URL string | Station icon URL |
| `tags` | string | Comma-separated genre tags |
| `countrycode` | string | ISO 3166-1 alpha-2 |
| `state` | string | State/province |
| `language` | string | Comma-separated language names |
| `codec` | string | Audio codec (MP3, AAC, OGG, etc.) |
| `bitrate` | integer | kbit/s |
| `hls` | 0 or 1 | Is HTTP Live Streaming |
| `votes` | integer | Cumulative all-time vote count |
| `clickcount` | integer | Clicks within last 24 hours |
| `lastcheckok` | 0 or 1 | Was online at last server check |
| `lastcheckoktime_iso8601` | ISO-8601 | Last successful health check |
| `geo_lat` / `geo_long` | double | Coordinates (nullable) |

### Common Pagination/Sorting Parameters

| Parameter | Type | Default | Description |
|---|---|---|---|
| `order` | string | `"name"` | Sort by: `name`, `votes`, `clickcount`, `clicktrend`, `changetimestamp`, etc. |
| `reverse` | boolean | `false` | Reverse sort order |
| `offset` | integer | `0` | Skip N results |
| `limit` | integer | `100000` | Max results |
| `hidebroken` | boolean | `false` | Exclude stations where `lastcheckok=0` |

### Key Endpoints

#### Metadata Lists

| Endpoint | Response |
|---|---|
| `GET /json/countries` | `[{name, iso_3166_1, stationcount}]` |
| `GET /json/languages` | `[{name, iso_639, stationcount}]` |
| `GET /json/tags` | `[{name, stationcount}]` |

#### Ranked Station Lists

| Endpoint | Description |
|---|---|
| `GET /json/stations/topclick[/<count>]` | Most clicked (last 24h) |
| `GET /json/stations/topvote[/<count>]` | Most voted (all time) |
| `GET /json/stations/lastclick[/<count>]` | Most recently clicked |
| `GET /json/stations/lastchange[/<count>]` | Most recently added/changed |

#### Browse by Attribute

| Endpoint | Match |
|---|---|
| `/json/stations/bycountrycodeexact/<code>` | Exact country code |
| `/json/stations/bylanguageexact/<term>` | Exact language match |
| `/json/stations/bytagexact/<term>` | Exact tag match |
| `/json/stations/byuuid?uuids=<csv>` | Batch fetch by UUIDs |

#### Advanced Search

`GET/POST /json/stations/search`

| Parameter | Type | Description |
|---|---|---|
| `name` | string | Station name substring |
| `countrycode` | string | ISO 3166-1 alpha-2 |
| `language` | string | Language name |
| `tag` | string | Single tag |
| `codec` | string | Audio codec |
| `bitrateMin` | integer | Min bitrate (kbps) |
| `bitrateMax` | integer | Max bitrate (kbps) |

Plus all pagination/sorting params.

#### Click Counting

`GET /json/url/<stationuuid>` — Call on every play. Returns `{ok, message, stationuuid, name, url}`.

#### Voting

`GET /json/vote/<stationuuid>` — One vote per IP per station per 10 minutes.

---

## Architecture

```
┌─────────────────────────────────────────────────────────────┐
│                       UI (ratatui)                          │
│  Layout, screens (Home, Search, Browse, Favorites,          │
│  Recent), components (StationRow, MiniPlayer, Favicon)      │
├─────────────────────────────────────────────────────────────┤
│                    App State (App struct)                    │
│  Active tab, cursor positions, search state, browse state   │
│  Shared via Arc<Mutex<App>> between render and event threads │
├─────────────────────────────────────────────────────────────┤
│                       Services                              │
│  RadioBrowserService (async, Arc<Mutex>)                    │
│  AudioService (sync, dedicated thread, channel control)     │
│  FavoritesService (sync, Arc<Mutex>)                        │
│  HistoryService (sync, Arc<Mutex>)                          │
│  ImageCacheService (async, Arc<Mutex>)                      │
├─────────────────────────────────────────────────────────────┤
│                  Models & Persistence                       │
│  Station (serde), Country, Language, Tag                    │
│  FavoriteStation (JSON), HistoryEntry (JSON)                │
│  Server cache (JSON), Favicon disk cache                    │
├─────────────────────────────────────────────────────────────┤
│                External Crates                              │
│  reqwest, rodio, ratatui, crossterm, ratatui-image          │
└─────────────────────────────────────────────────────────────┘
```

### Key Architectural Decisions

| Decision | Rationale |
|---|---|
| `Arc<Mutex<T>>` for shared services | Safe sharing between tokio tasks and the render loop without unsafe code |
| Audio in a dedicated `std::thread` | rodio's `Sink` is not `Send`; bridging sync audio with async control via `std::sync::mpsc` is cleaner than unsafe workarounds |
| ICY metadata via custom `Read` wrapper | Strips metadata bytes before feeding to rodio decoder; sends parsed metadata via channel to the UI thread |
| JSON files for persistence | No heavy ORM or database; favorites/history are small (<50 entries). Atomic writes via temp file + rename |
| `dirs` crate for data paths | Correct per-OS conventions without hardcoding paths |
| Single `App` struct for all UI state | Avoids distributed mutable state; render and event handling always operate on the same snapshot |
| `tracing` to file, not stderr | stderr would corrupt the TUI; log to `{data_dir}/libreradio-tui.log` |

---

## Project Structure

```
libreradio-tui/
├── Cargo.toml
├── src/
│   ├── main.rs               # tokio::main; terminal setup/teardown; event loop
│   ├── app.rs                # App struct (all UI state); screen routing; key dispatch
│   ├── events.rs             # AppEvent enum; crossterm key → AppEvent mapping
│   │
│   ├── models/
│   │   ├── mod.rs
│   │   ├── station.rs        # Station struct (serde from API JSON + computed helpers)
│   │   ├── country.rs        # Country struct
│   │   ├── language.rs       # Language struct
│   │   ├── tag.rs            # Tag struct
│   │   ├── favorite.rs       # FavoriteStation struct (serde + local JSON)
│   │   ├── history.rs        # HistoryEntry struct (serde + local JSON)
│   │   └── error.rs          # AppError enum (thiserror)
│   │
│   ├── services/
│   │   ├── mod.rs
│   │   ├── radio_browser.rs  # reqwest API client; server discovery; rotation + retry
│   │   ├── audio.rs          # rodio Sink wrapper; ICY metadata reader; PlaybackState
│   │   ├── favorites.rs      # JSON CRUD for FavoriteStation; atomic file writes
│   │   ├── history.rs        # JSON CRUD for HistoryEntry; dedup; 50-entry limit
│   │   └── image_cache.rs    # Memory HashMap + disk cache; ratatui-image protocol detect
│   │
│   └── ui/
│       ├── mod.rs
│       ├── layout.rs         # Root frame: tab bar + content area + mini player bar
│       ├── screens/
│       │   ├── mod.rs
│       │   ├── home.rs       # Sectioned carousels + vertical lists
│       │   ├── search.rs     # Search input + filter chips + paginated results
│       │   ├── browse.rs     # Countries / Languages / Tags picker + drill-down
│       │   ├── station_list.rs  # Reusable paginated list (browse drill-down)
│       │   ├── favorites.rs  # Favorites list with reorder/delete
│       │   └── history.rs    # Recent history list
│       └── components/
│           ├── mod.rs
│           ├── station_row.rs  # Row widget: logo + name + tags + codec badge
│           ├── mini_player.rs  # Bottom status bar: station info + key hint bar
│           └── favicon.rs      # ratatui-image widget with text-glyph fallback
│
└── tests/
    ├── radio_browser_tests.rs
    ├── favorites_tests.rs
    └── history_tests.rs
```

---

## Detailed Component Specifications

### Models

#### `station.rs`

```rust
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case")]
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
    pub fn stream_url(&self) -> Option<&str> { /* url_resolved ?? url */ }
    pub fn favicon_https(&self) -> Option<String> { /* upgrade http:// → https:// */ }
    pub fn tag_list(&self) -> Vec<&str> { /* split by comma, trim, drop empties */ }
    pub fn bitrate_label(&self) -> String { /* "128k" or "—" */ }
    pub fn is_online(&self) -> bool { self.lastcheckok == Some(1) }
    pub fn flag_emoji(&self) -> Option<String> { /* countrycode → regional indicator pair */ }
}
```

#### `favorite.rs`

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FavoriteStation {
    pub stationuuid: String,
    pub name: String,
    pub url_resolved: String,
    pub favicon_url: Option<String>,
    pub tags: Option<String>,
    pub countrycode: Option<String>,
    pub language: Option<String>,
    pub codec: Option<String>,
    pub bitrate: u32,
    pub added_at: DateTime<Utc>,
    pub sort_order: usize,
}

impl FavoriteStation {
    pub fn from_station(station: &Station, sort_order: usize) -> Self { ... }
    pub fn to_station(&self) -> Station { ... }  // minimal Station for replay
}
```

#### `history.rs`

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: Uuid,
    pub stationuuid: String,
    pub name: String,
    pub url_resolved: String,
    pub favicon_url: Option<String>,
    pub codec: Option<String>,
    pub bitrate: u32,
    pub countrycode: Option<String>,
    pub played_at: DateTime<Utc>,
}
```

#### `error.rs`

```rust
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("No internet connection")]
    NetworkUnavailable,
    #[error("Could not discover radio servers")]
    ServerDiscoveryFailed,
    #[error("Server error ({0})")]
    ServerError(u16),
    #[error("Failed to read server response")]
    DecodingFailed(#[from] serde_json::Error),
    #[error("Invalid stream URL")]
    StreamUrlInvalid,
    #[error("Playback failed: {0}")]
    PlaybackFailed(String),
    #[error("No servers available")]
    NoServersAvailable,
}
```

---

### Services

#### `radio_browser.rs`

```rust
pub struct RadioBrowserService {
    client: reqwest::Client,         // User-Agent header set globally
    servers: Vec<String>,            // discovered + shuffled
    current_index: usize,
    server_cache_path: PathBuf,
}

impl RadioBrowserService {
    pub async fn new() -> Result<Self, AppError>;
    pub async fn resolve_servers(&mut self) -> Result<(), AppError>;

    // Fetches
    pub async fn fetch_top_by_clicks(&self, limit: usize) -> Result<Vec<Station>, AppError>;
    pub async fn fetch_top_by_votes(&self, limit: usize) -> Result<Vec<Station>, AppError>;
    pub async fn fetch_last_click(&self, limit: usize) -> Result<Vec<Station>, AppError>;
    pub async fn fetch_last_change(&self, limit: usize) -> Result<Vec<Station>, AppError>;
    pub async fn fetch_local_stations(&self, countrycode: &str, limit: usize) -> Result<Vec<Station>, AppError>;
    pub async fn search_stations(&self, params: SearchParams) -> Result<Vec<Station>, AppError>;
    pub async fn fetch_countries(&self) -> Result<Vec<Country>, AppError>;
    pub async fn fetch_languages(&self) -> Result<Vec<Language>, AppError>;
    pub async fn fetch_tags(&self, limit: usize) -> Result<Vec<Tag>, AppError>;
    pub async fn fetch_by_country(&self, code: &str, params: ListParams) -> Result<Vec<Station>, AppError>;
    pub async fn fetch_by_language(&self, lang: &str, params: ListParams) -> Result<Vec<Station>, AppError>;
    pub async fn fetch_by_tag(&self, tag: &str, params: ListParams) -> Result<Vec<Station>, AppError>;
    pub async fn fetch_stations_by_uuids(&self, uuids: &[&str]) -> Result<Vec<Station>, AppError>;

    // Analytics (fire-and-forget via tokio::spawn)
    pub fn track_click(&self, stationuuid: &str);
    pub async fn vote(&self, stationuuid: &str) -> Result<VoteResponse, AppError>;

    // Internal: rotate server on failure, retry once
    async fn request<T: DeserializeOwned>(&mut self, path: &str, params: &[(&str, &str)]) -> Result<T, AppError>;
    fn rotate(&mut self);
}

pub struct SearchParams {
    pub name: Option<String>,
    pub countrycode: Option<String>,
    pub language: Option<String>,
    pub codec: Option<String>,
    pub bitrate_min: Option<u32>,
    pub order: String,           // default "clickcount"
    pub reverse: bool,           // default true
    pub limit: usize,            // default 50
    pub offset: usize,           // default 0
    pub hidebroken: bool,        // default true
}

pub struct ListParams {
    pub order: String,
    pub reverse: bool,
    pub limit: usize,
    pub offset: usize,
}
```

#### `audio.rs`

Audio runs in a dedicated `std::thread` to keep `rodio::Sink` on a stable thread. Control messages arrive via `std::sync::mpsc`.

```rust
pub enum AudioCommand {
    Play { url: String, station_name: String },
    Pause,
    Resume,
    Stop,
    SetVolume(f32),
}

#[derive(Clone, Debug, PartialEq)]
pub enum PlaybackState {
    Idle,
    Connecting,
    Playing { station_name: String },
    Paused { station_name: String },
    Error { message: String },
}

pub struct IcyMetadata {
    pub stream_title: Option<String>,
    pub stream_url: Option<String>,
}

pub struct AudioService {
    cmd_tx: std::sync::mpsc::Sender<AudioCommand>,
    state: Arc<Mutex<PlaybackState>>,
    metadata: Arc<Mutex<Option<IcyMetadata>>>,
    last_played_url: Arc<Mutex<Option<String>>>,
}

impl AudioService {
    pub fn spawn() -> Self;
    pub fn play(&self, station: &Station);
    pub fn pause(&self);
    pub fn resume(&self);
    pub fn stop(&self);
    pub fn toggle(&self);
    pub fn set_volume(&self, volume: f32);
    pub fn state(&self) -> PlaybackState;
    pub fn icy_metadata(&self) -> Option<IcyMetadata>;
}
```

**ICY metadata reader:** A custom `IcyReader<R: Read>` wraps the raw HTTP response body. It reads the `icy-metaint` response header, counts bytes, and at every `metaint`-byte boundary reads a variable-length metadata block, strips it, and sends parsed `StreamTitle` to a channel. The audio bytes (with metadata stripped) are exposed as a `Read` impl fed to `rodio::Decoder`.

**HTTP audio stream flow:**
1. Open `reqwest::blocking::Client` in the audio thread
2. Set `Icy-MetaData: 1` request header
3. Read `Icy-Metaint: N` from response headers
4. Wrap response body in `IcyReader`
5. Feed `IcyReader` to `rodio::Decoder::new_mp3()` (or auto-detect)
6. Play via `rodio::Sink`

#### `favorites.rs`

```rust
pub struct FavoritesService {
    path: PathBuf,   // {data_dir}/favorites.json
    data: Vec<FavoriteStation>,
}

impl FavoritesService {
    pub fn load(data_dir: &Path) -> Result<Self, AppError>;
    pub fn all(&self) -> &[FavoriteStation];
    pub fn is_favorite(&self, stationuuid: &str) -> bool;
    pub fn add(&mut self, station: &Station) -> Result<(), AppError>;
    pub fn remove(&mut self, stationuuid: &str) -> Result<(), AppError>;
    pub fn move_up(&mut self, stationuuid: &str) -> Result<(), AppError>;
    pub fn move_down(&mut self, stationuuid: &str) -> Result<(), AppError>;
    pub fn update_from_server(&mut self, updated: Vec<Station>) -> Result<(), AppError>;

    fn save(&self) -> Result<(), AppError>;  // atomic: write temp file, rename
}
```

#### `history.rs`

```rust
pub struct HistoryService {
    path: PathBuf,   // {data_dir}/history.json
    entries: Vec<HistoryEntry>,
}

impl HistoryService {
    pub fn load(data_dir: &Path) -> Result<Self, AppError>;
    pub fn recent(&self, limit: usize) -> &[HistoryEntry];
    pub fn record(&mut self, station: &Station) -> Result<(), AppError>;
    // Dedup: if same stationuuid played within 30 min, update played_at instead
    // Limit: remove oldest entries beyond 50
    pub fn clear(&mut self) -> Result<(), AppError>;

    fn save(&self) -> Result<(), AppError>;
}
```

#### `image_cache.rs`

```rust
pub struct ImageCacheService {
    memory: HashMap<String, DynamicImage>,   // URL → image
    cache_dir: PathBuf,                      // {cache_dir}/favicons/
}

impl ImageCacheService {
    pub fn new(cache_dir: PathBuf) -> Self;
    pub fn get_cached(&self, url: &str) -> Option<&DynamicImage>;  // memory only, sync
    pub async fn fetch(&mut self, url: &str) -> Option<DynamicImage>;
    // 1. Check memory cache
    // 2. Check disk cache (SHA-256 of URL as filename)
    // 3. Download via reqwest
    // 4. Store in both; return None on any error
    fn disk_path(&self, url: &str) -> PathBuf;  // {cache_dir}/{sha256(url)}
}
```

---

### UI

#### `layout.rs`

Renders the three-zone layout on every tick:

```
[ tab_bar       ] — 1 line
[ content_area  ] — terminal height minus 3
[ mini_player   ] — 2 lines
```

Active tab is highlighted. Content area delegates to the active screen module.

#### `mini_player.rs`

Two-line bar:
- Line 1: `♫ {station_name}  [{codec} {bitrate}]  ▶ Playing  {track_title} — {artist}`
- Line 2: key hint bar — `[f:fav] [space:pause] [s:stop] [←:prev] [→:next] [?:help]`

When idle: `No station playing` centered on line 1.

States:
- **Idle:** muted styling
- **Connecting:** spinner animation + "Connecting..."
- **Playing:** green status indicator
- **Paused:** yellow indicator
- **Error:** red indicator + short error message (truncated to fit)

#### `favicon.rs`

Renders a station logo as a ratatui widget. On first render, checks `ImageCacheService::get_cached()` (sync). If miss, spawns a tokio task to fetch asynchronously and stores the result. On next render (after fetch), displays the image.

Image display uses `ratatui-image`'s `StatefulImage` widget. Protocol is auto-detected once at app startup and stored globally. If the detected protocol is `Unsupported`, renders a text placeholder: `~O~` (antenna glyph in block characters).

#### `station_row.rs`

```
 ┌──────────────────────────────────────────────────────┐
 │ [favicon 2-row] Station Name                MP3 128k │
 │                 rock, jazz                  🇦🇷 AR   │
 └──────────────────────────────────────────────────────┘
```

When the row is selected (cursor on it):
- Background highlighted
- Key hints shown in right margin

When the station is currently playing:
- `▶` prefix on station name

---

### App Entry Point

#### `main.rs`

```rust
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // 1. Initialize tracing to log file
    // 2. Detect terminal image protocol (ratatui-image)
    // 3. Set up crossterm raw mode + alternate screen
    // 4. Load services: FavoritesService, HistoryService, ImageCacheService
    // 5. Start AudioService thread
    // 6. Start RadioBrowserService (server discovery)
    // 7. Construct App state
    // 8. Run event loop:
    //    - Poll crossterm events (non-blocking)
    //    - Map keys → AppEvent
    //    - App::handle_event(&event) updates state
    //    - Render App with ratatui terminal.draw()
    //    - Flush pending async data (network results) into App state
    // 9. On quit: restore terminal, join audio thread
}
```

**Terminal teardown must run even on panic.** Use a `scopeguard` or catch panics to restore raw mode / alternate screen, otherwise the user's terminal is left in an unusable state.

---

## Implementation Phases

### Phase 1: Foundation
**Goal:** App builds, discovers servers, fetches and displays top stations in a list.

1. `Cargo.toml` with all dependencies
2. `AppError` (thiserror)
3. `Station`, `Country`, `Language`, `Tag` models
4. `RadioBrowserService` — server discovery + `fetch_top_by_clicks`
5. Basic `main.rs` — raw mode, alternate screen, event loop, quit on `q`
6. `layout.rs` — tab bar + content area + mini player (static placeholder)
7. `home.rs` — flat list of top stations (no carousels yet)
8. `station_row.rs` — name + codec + bitrate (no logo yet)

**Verify:** `cargo run` launches, fetches top stations, displays list, `q` quits cleanly.

**Implementation notes (Phase 1):**

- **lib + bin split.** Integration tests in `tests/` can only reach a *library* crate, not a
  binary-only one. Added `src/lib.rs` (`pub mod app/events/models/services/ui`); `main.rs` is a
  thin shell that `use`s `libreradio_tui::…`. Do this from the start of any Rust project that
  wants `tests/`.
- **Server discovery via `/json/servers`.** Chose the official HTTP server-list endpoint over the
  literal DNS-A + reverse-PTR algorithm — same dynamic/cached/fallback behavior with zero extra
  dependencies (`hickory-resolver` would have been needed otherwise).
- **`&self` + `AtomicUsize` rotation, not `&mut self`.** The plan's `request(&mut self)` would
  force an `Arc<Mutex>` whose lock is held across `.await`, serializing the concurrent Home
  fetches of Phase 3+. Storing the round-robin index in an `AtomicUsize` keeps all fetch methods
  `&self` and lock-free. Retry = exactly two attempts (initial + one rotated retry) per SPEC.
- **Typed decode errors.** `reqwest::Error` ≠ `serde_json::Error`, so `AppError::DecodingFailed
  (#[from] serde_json::Error)` only works if you read the body as text and call
  `serde_json::from_str` yourself (not `resp.json()`). This also lets non-2xx map to
  `ServerError(status)` before any parse.
- **`reqwest` with `rustls-tls`, `default-features = false`.** Avoids OpenSSL/native-tls system
  deps across Linux/macOS/Windows.
- **std-only shuffle.** A tiny xorshift Fisher-Yates seeded from `SystemTime` shuffles the server
  list without pulling in `rand`.
- **Dependency scope.** Only Phase-1 crates were added; `rodio`, `image`, `ratatui-image`,
  `sha2`, and the persistence crates (`chrono`/`uuid`) are deferred to the phases that use them,
  keeping build times and CI (no ALSA headers needed yet) lean. The Phase 1 set is exactly:
  `ratatui`, `crossterm`, `tokio`, `reqwest`, `serde`, `serde_json`, `anyhow`, `thiserror`,
  `tracing`, `tracing-subscriber`, `dirs`, plus `mockito` (dev).
- **mockito gotcha (time sink).** With `mock("GET", path)` and **no** `.match_query(...)`,
  mockito 1.x requires an *empty* query string; a request with `?limit=…` falls through and
  mockito returns **501**, which surfaced as `ServerError(501)`. Fix: add
  `.match_query(Matcher::Any)` (or assert specific params with `Matcher::UrlEncoded`).
- **Poll-based event loop.** `crossterm::event::poll(200ms)` in the `#[tokio::main]` (multi-thread)
  loop; the async fetch runs on a worker thread and delivers results over a `std::sync::mpsc`
  channel drained each tick. Simpler than `EventStream` + `futures` for Phase 1.
- **Panic-safe teardown.** A panic hook restores raw mode / leaves the alternate screen / shows
  the cursor *before* chaining the default hook, so a panic never leaves the terminal wedged.
- **`Frame::area()`** is the ratatui 0.29 method (`size()` is deprecated).

**Post-Phase-1 follow-ups (hardening):**

- **`Cargo.lock` is tracked** (removed from `.gitignore`) — reproducible builds for a binary.
- **CI** at `.github/workflows/ci.yml`: `fmt --check` + `clippy -D warnings` + `build` + `test`
  on `ubuntu-latest`, installing `libasound2-dev` ahead of Phase 2's rodio dependency.
- **Async event loop.** Replaced the poll-based loop with `crossterm::EventStream` +
  `tokio::select!` over input / `tokio::sync::mpsc` results / a redraw heartbeat. Needs the
  crossterm `event-stream` feature and `tokio-stream` (for `StreamExt::next`). Name the stream
  something other than `events` to avoid shadowing the `events` module.
- **Discovery is testable** by threading an injectable `discovery_url` through
  `resolve_servers`/`discover_from_network` (the `new()` path still uses the `DISCOVERY_URL`
  constant). Cache helpers are tested with a unique `std::env::temp_dir()` path — no `tempfile`
  crate.
- **UI render tests** use ratatui `TestBackend`; flatten the buffer via `buffer.area` +
  `buffer[(x, y)].symbol()` and assert on substrings.

### Phase 2: Audio Playback
**Goal:** Press `Enter` on a station → it plays. Mini player updates.

1. `audio.rs` — `AudioService::spawn()`, `AudioCommand`, `PlaybackState`
2. `IcyReader` — strips ICY metadata blocks, sends parsed title/artist via channel
3. Wire `Enter` → `AudioCommand::Play` → mini player reflects state
4. `mini_player.rs` — live state rendering (connecting, playing, paused, error)
5. `Space` → toggle, `s` → stop

**Verify:** Station plays audio, mini player shows state, `Space` pauses/resumes, `s` stops.

**Implementation notes:**
- `rodio::Decoder::new()` requires `Read + Seek`. For live HTTP streams (non-seekable), use `rodio::Decoder::new_mp3()` which only needs `Read`.
- HLS streams (where `hls == 1`) cannot be decoded by rodio directly. Skip HLS stations for now (show error: "HLS streams not supported yet").
- Run the `reqwest::blocking::Client` call inside `std::thread::spawn` — do NOT use `reqwest::blocking` inside a tokio thread.

### Phase 3: Navigation & Browse
**Goal:** All 5 tabs functional. Browse by country, language, tag with drill-down.

1. Tab switching with `1`–`5`
2. `browse.rs` — 3-item menu: Countries / Languages / Tags
3. `station_list.rs` — reusable paginated list
4. `RadioBrowserService` — add `fetch_countries`, `fetch_languages`, `fetch_tags`, `fetch_by_*`
5. Drill-down navigation (push/pop screen stack in App state)
6. Pagination (`Page Down` / reach bottom → load next page)
7. Sort picker (`o` key) — Clicks / Name

**Verify:** Can browse countries → pick one → see station list → paginate → play.

### Phase 4: Search
**Goal:** Search by name with filters, paginated results.

1. `search.rs` — search input + filter chip row + results list
2. Debounced search (400ms via `tokio::time::sleep` + abort handle)
3. `RadioBrowserService::search_stations` with `SearchParams`
4. Filter picker overlays (country code, language, codec, min bitrate)
5. `x` clears filters; `Tab` cycles focus

**Verify:** Typing in search bar returns results after 400ms. Filters narrow results. Pagination works.

### Phase 5: Persistence
**Goal:** Favorites and history persist across restarts.

1. `FavoritesService` — JSON CRUD, atomic write, sort order
2. `HistoryService` — JSON CRUD, 30-min dedup, 50-entry limit
3. `favorites.rs` screen — list, reorder (`Shift+↑/↓`), delete (`f`/`Delete`)
4. `history.rs` screen — recent list, relative timestamps, clear all
5. `f` keybinding wires everywhere (station rows, mini player)
6. Auto-vote on add-favorite (RadioDroid behavior)
7. Server sync on `r` in favorites screen

**Verify:** Favorite a station → restart → it's still there. History records plays. Dedup prevents duplicates within 30 min.

### Phase 6: Station Logos
**Goal:** Favicons load and display using the best available protocol.

1. `image_cache.rs` — memory HashMap + disk cache (SHA-256 filenames)
2. `favicon.rs` — `ratatui-image` widget with text fallback
3. Protocol detection on startup — stored in `App` state
4. Wire `favicon.rs` into `station_row.rs` and `mini_player.rs`

**Verify:** In Kitty/iTerm2: logos display inline. In other terminals: `~O~` placeholder shown. Cached on second load.

### Phase 7: Polish
**Goal:** Error states, voting, help overlay, offline detection.

1. Error display in all screens (with `r` to retry)
2. `v` keybinding → vote → show result in mini player status
3. `?` → help overlay (key bindings reference)
4. Network offline detection (`NWPathMonitor` equivalent: check on request failure)
5. Home screen carousels (horizontal scroll sections for Favorites, Recently Played, etc.)
6. `R` → refresh home screen data
7. Context menu overlay on `Enter` (Play / Favorite / Vote / Copy URL / Visit Homepage)
8. Confirmation dialogs (quit while playing, clear history)

### Phase 8: Testing
**Goal:** Automated tests for services and critical logic.

1. `RadioBrowserService` tests — mock reqwest with `mockito` or test server; verify URL construction, JSON decoding, error handling, server rotation
2. `FavoritesService` tests — add/remove/reorder, sort_order consistency, atomic write
3. `HistoryService` tests — dedup within 30 min, enforce 50-entry limit, clear
4. `Station` model tests — `tag_list`, `favicon_https`, `bitrate_label`, `flag_emoji`
5. `IcyReader` tests — correct byte stripping at metaint boundaries, metadata parsing

**Test approach:** Unit tests in `#[cfg(test)]` modules within each file. Integration tests in `tests/` directory using real JSON fixtures from API responses.

---

## Important: No GUI Frameworks

Do **not** use egui, iced, tauri, or any native GUI toolkit. This is a pure terminal application. All rendering goes through ratatui + crossterm.

---

## Potential Improvements (Post-MVP)

- Sleep timer (countdown stops playback; shown in mini player)
- M3U export/import of favorites
- Geo search (nearest stations by lat/lon)
- Config file (`~/.config/libreradio-tui/config.toml`) for keybindings, default volume, image protocol override
- Station metadata detail overlay (codec, bitrate, last check time, homepage URL)
- Keyboard shortcut to copy stream URL to clipboard
