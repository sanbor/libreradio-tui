# LibreRadio TUI

Terminal UI internet radio player with zero ads, trackers, or telemetry. Powered by the [Radio Browser](https://www.radio-browser.info/) community database (30,000+ stations).
Cross-platform TUI counterpart to [LibreRadio iOS](https://github.com/sanbor/libreradio).

- Linux, macOS, Windows — one binary, no dependencies
- Station logos rendered inline (Kitty / iTerm2 / Sixel); text fallback for other terminals
- License: GPL-3.0

## Key Bindings

| Key | Action |
|---|---|
| `1`–`5` | Switch tab: Home / Search / Browse / Favorites / Recent |
| `↑` / `↓` | Navigate list |
| `Enter` | Play selected station |
| `Space` | Toggle play / pause |
| `s` | Stop |
| `f` | Toggle favorite on selected or currently playing station |
| `←` / `→` | Previous / next favorite while playing |
| `/` | Focus search input |
| `Tab` | Cycle focus within a screen |
| `Esc` | Go back / dismiss |
| `?` | Show help |
| `q` | Quit |

## Installation

### From source

```bash
git clone https://github.com/sanbor/libreradio-tui
cd libreradio-tui
cargo build --release
./target/release/libreradio-tui
```

### Cargo install

```bash
cargo install --git https://github.com/sanbor/libreradio-tui
```

## Development

This project is being built with Claude Code. Relevant files:

- [SPEC.md](SPEC.md) — behavioral truth: every screen, key binding, API call, and edge case
- [PLAN.md](PLAN.md) — architectural guide: file structure, patterns, phased delivery
- [.claude/commands/implement.md](.claude/commands/implement.md) — skill to implement features with `/implement <feature>`

### Prerequisites

- Rust 1.85+ (edition 2024)
- On Linux: ALSA dev headers (`apt install libasound2-dev` / `dnf install alsa-lib-devel`)

### Build

```bash
cargo build
```

### Run

```bash
cargo run
```

### Test

```bash
cargo test
```

To see only failures and summary:

```bash
cargo test 2>&1 | grep -E '(FAILED|test result)'
```

### CI

GitHub Actions runs build and tests on every push and PR to `main`.

## Data

All station data comes from [Radio Browser](https://www.radio-browser.info/). No account or API key needed. All data is public domain per the radio-browser.info project:

> All the data in the database is public domain. It is free to use and share under the CC0 1.0 Universal (CC0 1.0) Public Domain Dedication.

## Attribution

Special thanks to [Radio Browser](https://www.radio-browser.info/) which provides the station database. You can make a [donation](https://ko-fi.com/segleralex) or [contribute in other ways](https://www.radio-browser.info/faq).

Also to [RadioDroid](https://github.com/segler-alex/RadioDroid) from which the iOS app was inspired, and by extension this project.

## Support

[Create an issue](https://github.com/sanbor/libreradio-tui/issues/new) or email [hello+libreradio@borrazas.org](mailto:hello+libreradio@borrazas.org).
