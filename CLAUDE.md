# bg3bot: repository rules

A bot that plays Baldur's Gate 3 (Rust, `src/`) through a bridge preloaded into the game (Rust, `bridge/`). See
README.md for how it works. `sdv/` is the old Stardew Valley bot, kept only as reference until it is deleted.

## Rust rules (every change must keep these green)

| Rule | How it is kept here |
|---|---|
| Language version | Stable toolchain pinned in `rust-toolchain.toml`; `edition = "2021"` in `Cargo.toml` |
| Style and lint | `cargo fmt --check` (house style in `rustfmt.toml`: 200 columns) and `cargo clippy --all-targets -- -D warnings` |
| Static typing | `#![deny(warnings)]`, `#![deny(missing_docs)]` and `#![deny(clippy::missing_docs_in_private_items)]` in `src/lib.rs` and `src/main.rs`; `#![deny(warnings)]` in `tests/main.rs` |
| Docstrings | `///` on every item, private ones too (fields: a lower-case fragment; the rest: a sentence), `//!` on modules; `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps` must pass (and with `--document-private-items`) |
| Error handling | `Result<T, E>` and `?`; error types derive `thiserror::Error`; no `unwrap()`/`expect()` outside tests (`#![deny(clippy::unwrap_used, clippy::expect_used)]`, tests allowed by `clippy.toml`) |
| Resource management | RAII: files and sockets close on `Drop` |
| Data models | `serde` / `serde_json` with `#[derive(Serialize, Deserialize)]` for every model: what is written to disk (`memory.json`: `play::memory::Memory`) and what the bridge sends (events, the UI tree, answers). Bridge models read leniently: `#[serde(default)]` plus a `base::lenient` reader on each field, so a missing or mistyped field is its default; a bridge shape that differs from the model goes through a private `Raw...` struct and `#[serde(from = ...)]`. `serde_json::Value` is left only where JSON is open-ended: the bridge's answers before they are read into a model, Osiris arguments (strings and numbers of any built-in), and outgoing action parameters |
| Package manager | cargo, with `Cargo.toml` and `Cargo.lock` committed |
| CLI | `clap` derive API with subcommands and typed arguments (`src/cli.rs`: `run [--detach] [--new-game] [--speed X]`, `launch`, `stop`, `status`, `ui`, `osi call\|query NAME ARGS..`, `events`, `settings`, `service <action>`) |
| Progress bars | `indicatif` for long command-line work (none at present) |
| Run | `cargo run --release -- <cmd>` |
| Tests | `#[cfg(test)]` unit tests beside the code, integration tests in `tests/`; run with `cargo test --release` |
| `.gitignore` | ignores `/target` |

## Project rules

- No source file over 1,000 lines and no directory over 10 files (`tests/test_size.rs` enforces both, for `bridge/` too).
- Internal modules are `pub(crate)`; only what `main.rs` and `tests/` use is public (and documented).
- Verify changes against the live game (see README "Running 24/7"), not only with tests.
- The bot plays as a player could: it never teleports a character (no order farther than the engine walks), only
  ever runs one copy of the game, and keeps acting instead of waiting (see README "How it works").
