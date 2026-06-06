# LibreRadio TUI

Cross-platform terminal UI internet radio player powered by the [Radio Browser](https://www.radio-browser.info/) community database (30,000+ stations). TUI counterpart to [LibreRadio iOS](https://github.com/sanbor/libreradio) and [RadioDroid](https://github.com/segler-alex/RadioDroid) (Android).

- Linux, macOS, Windows — Rust, ratatui, no closed-source dependencies
- License: GPL-3.0

> **Current status:** Phase 1 (Foundation) complete — the app discovers servers, fetches the top-clicked stations, and displays them in a navigable list. Phases 2–8 not yet started.

---

## Data Source

Uses the Radio Browser public API. No authentication or API keys.

### Server Discovery

Servers are discovered dynamically — never hardcoded.

1. Query `https://all.api.radio-browser.info/json/servers` (the official server-list endpoint) for the current server hostnames. This is the supported equivalent of the DNS A/AAAA + reverse-lookup method and avoids a DNS-resolver dependency.
2. Shuffle results for load balancing
3. Cache in a local JSON file (`{data_dir}/servers.json`) with 24-hour TTL; reuse a fresh cache when discovery fails
4. Last-resort fallback: `de1.api.radio-browser.info`

On any API failure, rotate to the next discovered server (round-robin) and retry once. If the retry also fails, surface the error.

### Error Handling

| Condition | User Message | Recovery Hint |
|---|---|---|
| No network | No internet connection | Check your internet connection |
| Server discovery failed | Could not discover radio servers | Service may be temporarily unavailable |
| HTTP 4xx/5xx | Server error (N) | Try again |
| Bad JSON | Failed to read server response | Server returned unexpected response |
| Invalid stream URL | Invalid stream URL | Try a different station |
| Playback failure | Playback failed | Try playing again |
| No servers available | No servers available | Service may be temporarily unavailable |

---

## Data Model

### Station

Identity: `stationuuid` (globally unique).

Fields: name, stream URL, resolved stream URL, homepage, favicon URL, tags (comma-separated), country, country code, state, language, language codes, codec, bitrate (kbps), HLS flag, votes, click count (24h), click trend, last check OK, last check time, geo coordinates.

Derived behavior:
- Tag list: split by comma, trim whitespace, drop empties
- Prefer resolved stream URL; fall back to raw URL
- Favicon/homepage: `None` when empty string
- Favicon URLs: upgraded from `http://` to `https://` (many download clients enforce HTTPS for images)
- Stream URLs: `http://` allowed as-is (many stations only support HTTP)
- Bitrate label: `"128k"` format, or `"—"` when zero/missing
- Online: last check OK = 1

### Country

Name, ISO 3166-1 alpha-2 code, station count.

### Language

Name, optional ISO 639 code, station count.

### Tag

Name, station count.

### Favorite Station

Locally persisted snapshot: station UUID, name, resolved URL, favicon URL, tags, country code, language, codec, bitrate, date added, sort order (for manual reordering).

Persisted as JSON at `{data_dir}/favorites.json` where `data_dir` follows platform conventions (`~/.local/share/libreradio-tui` on Linux, `~/Library/Application Support/libreradio-tui` on macOS, `%APPDATA%\libreradio-tui` on Windows).

### History Entry

Locally persisted record: unique ID, station UUID, name, resolved URL, favicon URL, codec, bitrate, country code, date played.

Rules:
- Max 50 entries; oldest deleted when full
- If same station replayed within 30 minutes, update the timestamp instead of inserting (prevents flooding from network reconnects)

Persisted as JSON at `{data_dir}/history.json`.

---

## Terminal Layout

```
┌─────────────────────────────────────────────────────────────┐
│ [1:Home] [2:Search] [3:Browse] [4:Favorites] [5:Recent]     │  ← tab bar
├─────────────────────────────────────────────────────────────┤
│                                                             │
│                    < main content >                         │
│                                                             │
│                                                             │
│                                                             │
│                                                             │
│                                                             │
├─────────────────────────────────────────────────────────────┤
│ ♫ Station Name  [codec kbps]  ▶ Playing  Track - Artist    │  ← mini player
│   [f:fav] [space:pause] [s:stop] [←:prev] [→:next] [?:help]│
└─────────────────────────────────────────────────────────────┘
```

The mini player bar at the bottom is always visible. When nothing is loaded it shows `No station playing`.

---

## Key Bindings

### Global

| Key | Action |
|---|---|
| `1`–`5` | Switch tab: Home / Search / Browse / Favorites / Recent |
| `Space` | Toggle play / pause |
| `s` | Stop |
| `f` | Toggle favorite on selected station (or currently playing if nothing selected) |
| `←` / `→` | Previous / next favorite while playing |
| `?` | Show help overlay |
| `q` | Quit (with confirmation if playing) |

> When nothing is playing, `q` (and `Ctrl+C`) quit immediately — the confirmation only applies while audio is active (Phase 2+). The terminal is always restored on exit, including on panic.

### Navigation

| Key | Action |
|---|---|
| `↑` / `k` | Move cursor up |
| `↓` / `j` | Move cursor down |
| `Page Up` | Scroll up one page |
| `Page Down` | Scroll down one page |
| `Enter` | Confirm / play selected station |
| `Esc` | Go back / dismiss overlay |
| `Tab` | Cycle focus between panels within a screen |

### Search Screen

| Key | Action |
|---|---|
| `/` | Focus search input (from any screen) |
| (typing) | Debounced search (400ms after last keystroke) |
| `Tab` | Cycle: search input → filter chips → results list |
| `Enter` on chip | Toggle / clear that filter |

---

## Screens

### Home

Shows curated station sections.

| Section | Source | Limit | Layout |
|---|---|---|---|
| Favorites | User's favorited stations (local) | All | Horizontal list (scrollable) |
| Recently Played | User's play history (local), excluding favorites | 10 | Horizontal list |
| Local Stations | User's country (auto-detected from system locale, default "US") | 20 | Horizontal list |
| Top Stations | Most clicked in last 24h | 20 | Horizontal list |
| Most Voted | Most voted all time | 20 | Horizontal list |
| Recently Changed | Most recently added/changed | 10 | Vertical list |
| Now Playing | Most recently clicked by anyone | 10 | Vertical list |

Favorites and Recently Played load from local storage immediately, before network data arrives.

- All network sections load concurrently
- Loading indicator until data arrives; error line with retry (`r`) on failure
- Pull-to-refresh: `R` reloads all sections
- `↑` / `↓` moves between sections; `Enter` plays focused station

### Search

Find stations by name with optional filters.

1. Press `/` to focus search bar
2. Type query — results debounced 400ms after last keystroke
3. Results in a list sorted by click count descending
4. `Page Down` / reaching bottom loads next page (page size: 50)

#### Filters

Shown as chips below the search bar. `Tab` cycles focus to chips; `Enter` on a chip opens a picker for that filter.

| Filter | Description |
|---|---|
| Country code | ISO country code |
| Language | Language name |
| Codec | Audio codec |
| Minimum bitrate | Minimum kbps |

`x` clears all filters and re-searches.

#### States

| Condition | Display |
|---|---|
| No query entered | "Search for radio stations" hint |
| Searching | Spinner in status line |
| Results found | Station list |
| No results | "No stations found for '{query}'" |
| Error | Error message + `r` to retry |

### Browse

Browse stations organized by country, language, or tag.

#### Top Level

Three navigation items: Countries, Languages, Tags. `↑` / `↓` to select, `Enter` to open.

#### Category Lists

**Countries:** sorted alphabetically ascending by display name. Each row shows flag emoji, country display name, station count. `/` to filter list locally. `Enter` → station list for that country.

**Languages:** sorted by station count descending. Each row shows language name, station count. Languages with fewer than 1 station or names starting with non-letter characters are excluded. `Enter` → station list for that language.

**Tags:** sorted by station count descending. Each row shows tag name, station count. `Enter` → station list for that tag.

#### Station List (shared)

Paginated list used by all three categories:
- Page size: 100
- Default sort: click count descending
- `o` opens a sort picker: "Clicks" (default) / "Name"
- Sorting is server-side; changing sort resets pagination and re-fetches
- When sorted by name: stations are grouped into letter sections with letters shown as separators
- When sorted by clicks: flat list
- Scrolling to bottom loads next page

### Favorites

User-saved stations, persisted locally.

#### Actions

| Key | Action |
|---|---|
| `Enter` | Play selected station |
| `f` or `Delete` | Remove selected station from favorites |
| `Shift+↑` / `Shift+↓` | Reorder selected station (move up/down) |
| `r` (pull-to-refresh equiv.) | Sync with server (batch-fetch all UUIDs, update metadata, remove deleted) |

#### View

- List sorted by user-defined order
- Empty state: "No favorites yet — press `f` on a station to add it"

### Recent (History)

Automatic record of played stations.

- Recorded every time a station starts playing (subject to dedup/limit rules above)
- List sorted by most recent first
- Each row shows station name, codec/bitrate, relative timestamp ("2 hr. ago")
- `Enter` replays that station
- `x` clears all history (with confirmation)
- Empty state: "No listening history"

---

## Audio Playback

### Playback States

| State | Meaning |
|---|---|
| Idle | Nothing loaded |
| Connecting | Stream is connecting / buffering |
| Playing | Audio is playing |
| Paused | Stream stopped (live radio — no content to resume) |
| Error | Playback failed, with message |

### Actions

| Action | Behavior |
|---|---|
| Play station | Connect stream → start playback → track click. Records `last_played` for resume. |
| Pause | Stop streaming (live radio: pause = stop) |
| Resume | Reconnect to live stream. Falls back to `last_played` when `current_station` is nil. |
| Stop | Return to idle. `last_played` preserved. |
| Toggle | Pause if playing, resume if paused. From idle: replays `last_played` if available. |

### Click Tracking

Every time a user plays a station, a click is reported to the API. Fire-and-forget — errors are silently ignored.

### Voting

`v` on a selected or currently playing station casts a vote. One vote per IP per station per 10 minutes (server-enforced). Result shown in status line.

### ICY Metadata

Stream title and artist extracted from ICY inline metadata (`Icy-MetaData: 1` request header, `icy-metaint` response header). Displayed in the mini player bar. Falls back to station name when no metadata is available.

### System Events

Playback continues when the terminal is in the background (the process is running). On SIGINT/SIGTERM, the audio thread is cleanly shut down before exit.

---

## Station Row

Reusable list row used across all station lists.

```
 [logo] Station Name                           MP3 128k
        rock, jazz, classic                  🇦🇷 AR
```

- Left: optional station logo (if terminal supports images, sized ~2 rows tall), station name, tags or custom subtitle
- Right: codec badge and bitrate label
- Location line: flag emoji + country code + state/subdivision when available

Interactions (when row is focused):
- `Enter` → play
- `f` → toggle favorite
- `v` → vote

---

## Station Logo Display

Station favicons are displayed using `ratatui-image`, which auto-detects the terminal's graphics protocol:

| Protocol | Terminals |
|---|---|
| Kitty graphics | Kitty, Ghostty |
| iTerm2 inline | iTerm2, WezTerm |
| Sixel | mlterm, foot, xterm with sixel patch |
| Text fallback | All others (antenna `~O~` glyph) |

Two-tier cache:
1. Memory (in-process HashMap) — fast sync access
2. Disk (`{cache_dir}/favicons/`, filename = SHA-256 of URL)

On any download failure, the text placeholder is shown — never an error.

---

## Search Filters

| Filter | API Parameter |
|---|---|
| Country code | `countrycode` |
| Language | `language` |
| Codec | `codec` |
| Minimum bitrate | `bitrateMin` |

---

## Roadmap

### Phases

| Phase | Name | Status |
|---|---|---|
| 1 | Foundation: models, API client, server discovery, display top stations | ✅ Done |
| 2 | Audio: rodio playback, ICY metadata, mini player bar | Not started |
| 3 | Navigation: tab switching, browse (countries/languages/tags), paginated lists | Not started |
| 4 | Search: input, debounce, filter chips, pagination | Not started |
| 5 | Persistence: favorites and history as local JSON | Not started |
| 6 | Images: ratatui-image integration, disk cache, graceful fallback | Not started |
| 7 | Polish: error states, offline detection, voting, help overlay | Not started |
| 8 | Testing: unit tests for services, integration tests | Not started |

### Post-MVP

- Sleep timer
- M3U export/import
- Geo search (nearby stations)
- Config file (custom keybindings, default volume, preferred protocol)
