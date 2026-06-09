# Changelog

## 2026-06-06 — Phase 1 follow-ups: CI, lockfile, tests, async event loop

**Prompt:** (follow-up) act on the Phase 1 "what could be improved" items.

**Changes:**
- Track `Cargo.lock` (removed it from `.gitignore`) for reproducible binary builds.
- Added GitHub Actions CI (`.github/workflows/ci.yml`): `fmt --check`, `clippy -D warnings`,
  `build`, and `test` on `ubuntu-latest`, with `libasound2-dev` installed for Phase 2 audio.
- Covered the previously-untested server discovery + cache path: refactored
  `resolve_servers`/`discover_from_network` to take an injectable `discovery_url`, and added
  mockito + temp-dir unit tests for discovery (dedupe/https, non-2xx, empty, bad JSON), the cache
  helpers (round-trip, atomic write leaves no `.tmp`, stale/empty/missing → `None`), and
  `resolve_servers` orchestration (network→cache→fallback, and cache-write on success).
- Migrated the event loop to `crossterm::EventStream` + `tokio::select!` over input, async
  results (`tokio::sync::mpsc`), and a redraw heartbeat (replaces `event::poll` + `std::mpsc`).
  Added the crossterm `event-stream` feature and `tokio-stream`.
- Added `tests/ui_render_tests.rs` using ratatui `TestBackend` to snapshot the Home
  loading/error/loaded/empty states, the tab bar, the placeholder tabs, and the mini player.
- Test count: 36 → 53 (no network required).

## 2026-06-06 — Phase 1: Foundation

**Prompt:** `/implement Phase 1: Foundation`

**Changes:**
- Added Phase-1 dependencies to `Cargo.toml` (ratatui, crossterm, tokio, reqwest+rustls, serde,
  serde_json, anyhow, thiserror, tracing, tracing-subscriber, dirs; mockito as dev-dep);
  deferred audio/image/persistence crates to later phases.
- Split into a library + binary crate (`src/lib.rs` + thin `src/main.rs`) so integration tests
  can exercise the services.
- Models (`src/models/`): `AppError` (thiserror; `Display`/recovery hints match the SPEC error
  table), `Station` with computed helpers (`stream_url`, `favicon_https`, `homepage`, `tag_list`,
  `bitrate_label`, `is_online`, `flag_emoji`), and `Country`/`Language`/`Tag`.
- `RadioBrowserService` (`src/services/radio_browser.rs`): dynamic server discovery via the
  official `GET /json/servers` endpoint, 24h JSON cache (atomic write) with `de1` fallback,
  round-robin rotation + single retry on failure, and `fetch_top_by_clicks`. Methods are `&self`
  (lock-free `AtomicUsize` rotation index).
- App core: `events.rs` (crossterm key → `AppEvent`), `app.rs` (`App`/`Tab`/`HomeState` +
  `handle_event` state machine), and `main.rs` (tokio runtime, raw mode + alternate screen,
  panic-safe terminal teardown, poll-based event loop, async fetch delivered over an mpsc channel,
  file-based `tracing` logging).
- UI (`src/ui/`): three-zone `layout.rs` (tab bar / content / mini player), `screens/home.rs`
  (loading / error+retry / scrollable list states), `components/station_row.rs` (name + tags +
  codec/bitrate + flag, no logo yet), and a static `components/mini_player.rs` placeholder.
- Tests: unit tests for model helpers, key mapping, and app state transitions (31), plus
  mockito-based integration tests for `RadioBrowserService` — success, HTTP 500, server rotation,
  malformed JSON, and the empty-server-list case (5). All 36 pass with no network access.
- Docs: refined `SPEC.md` (discovery via `/json/servers`, quit-without-confirmation edge case,
  phase status) and `PLAN.md` (Phase 1 implementation notes).

**Notes:**
- Followed the repo's declared edition 2024 / MSRV 1.85 (not the command template's 2021/1.75).
- `Enter`/`Space`/`s`/`f` and the non-Home tabs are intentionally inert/placeholder until their
  phases; the keys are mapped but currently no-ops.
