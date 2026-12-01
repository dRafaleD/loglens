# loglens

[![CI](https://github.com/dRafaleD/loglens/actions/workflows/ci.yml/badge.svg)](https://github.com/dRafaleD/loglens/actions/workflows/ci.yml)
[![Rust](https://img.shields.io/badge/rust-2021-orange.svg)](https://www.rust-lang.org/)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

An interactive terminal (TUI) viewer for JSONL, NDJSON, and structured log files built with **Rust** and **Ratatui**.

![loglens demo](assets/demo.svg)

## Features

- **Color-coded log table:** Automatically detects `ERROR`, `WARN`, `INFO`, `DEBUG`, and `TRACE` levels
- **Live search (`/`):** Filter entries interactively across messages, services, and raw JSON fields
- **Level filtering (`f`):** Cycle through `ALL → ERROR → WARN → INFO → DEBUG`
- **JSON Inspector pane (`d`):** View pretty-printed JSON for the selected entry with scroll support (`J`/`K`)
- **Bookmarks & export (`m`, `b`, `e`):** Bookmark key rows (`★`), filter bookmarked entries, and export filtered logs to `loglens-export.jsonl`
- **Live tailing (`--follow` / `F`):** Watch growing log files in real time like `tail -f` with auto-scroll
- **Startup CLI filters:** Pre-filter on launch using `--level error` and `--search timeout`
- **Plain-text fallback:** Works seamlessly on mixed JSONL and plain-text `.log` files

## Installation

```bash
cargo install --git https://github.com/dRafaleD/loglens
```

Or build locally:

```bash
git clone https://github.com/dRafaleD/loglens.git
cd loglens
cargo build --release
```

## Quick Start

```bash
# Launch with the included sample log file
cargo run -- examples/sample.jsonl

# Watch a live log file in real time
loglens --follow /path/to/app.jsonl

# Open pre-filtered to ERROR entries matching "timeout"
loglens examples/sample.jsonl --level error --search timeout
```

## Keybindings

| Key | Action |
| --- | --- |
| `j` / `↓` | Move down |
| `k` / `↑` | Move up |
| `PgUp` / `PgDn` | Jump 15 rows |
| `g` / `G` | Jump to top / bottom |
| `/` | Live search mode |
| `f` | Cycle log level filter |
| `F` | Toggle live follow mode |
| `m` | Bookmark / unbookmark selected row (`★`) |
| `b` | Toggle bookmarked-only filter |
| `e` | Export filtered entries to `loglens-export.jsonl` |
| `c` | Clear active search & level filters |
| `d` | Toggle JSON inspector pane |
| `J` / `K` | Scroll inspector pane down / up |
| `q` / `Esc` | Quit |

## License

This project is licensed under the [MIT License](LICENSE).
