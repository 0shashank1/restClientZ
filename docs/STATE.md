# STATE (keep under 60 lines; overwrite fields, don't append history)
Last updated: 2026-11-28T06:50:00Z by OpenCode Agent
Current milestone: M5 - LSP base (M0-M4 tagged `m0-done`…`m4-done`)
Current task: M5-T4 - diagnostics done; next M5-T5 (document symbols)
Last green commit: current HEAD (M5-T4; workspace check/fmt/clippy/tests/deny/audit green)
Baseline: green for all locally runnable checks; wasm + Zed UI + GitHub Actions + nightly fuzz smoke unverified locally

## Current task plan (M5-T4, all done)
- Added a 150 ms debounced diagnostics worker: change events coalesce per URI, close wins, stale versions are skipped, and `didClose` clears diagnostics.
- Syntax codes/ranges/severities and typed resolver errors map to stable LSP diagnostics; messages are fixed strings so no secret values are echoed (D-055).
- System expressions and saved-request variables are skipped until settings/response loading exist; recorded as a known M5 limitation.
- Unit tests plus a publish/clear transcript pass; full workspace check/fmt/clippy/tests/deny/audit green.

## Completed milestones / tasks
- M0/M1/M2/M3 gates: done, tagged `m0-done`, `m1-done`, `m2-done`, `m3-done`.
- M4: T0 `47448e2` … T9 `60d946f`, GATE `98b19b3`; tagged `m4-done` (merge `10cf13e` adds no content).
- M5: T0 `666a99a`, T1 `34809dc`, T2 `713ff01`, T3 `36b9cc0`, T4 current HEAD; next M5-T5.
- M5-T4 verification: check/fmt/clippy/tests green, `deny check` green, `audit` green with 300 locked crates/no vulnerabilities; 13 LSP unit tests + 2 LSP transcripts pass.

## Last verification (actual results, 2026-11-28, M4-GATE clean clone at 60d946f)
- `cargo check --workspace --all-targets` → clean.
- `cargo fmt --all -- --check` → clean.
- `cargo clippy --workspace --all-targets -- -D warnings` → clean.
- `cargo test --workspace` → 0 failed (19 CLI unit + 6 CLI e2e + 54 core unit + 4 core proptest + 35 http unit + 11 transport integration + 5 format integration + 3 curl integration + 64 syntax + 3 snapshot + 2 syntax proptest + 1 boundary).
- `cargo doc --workspace --no-deps` → clean.
- `cargo test --workspace --doc` → green (pre-existing cdylib doc-test warning for `restclient-ext` only).
- `cargo deny check` and `cargo deny --manifest-path fuzz/Cargo.toml check` → advisories/bans/licenses/sources ok (pre-existing allow-list warnings only).
- `cargo audit` → 1571 advisories, 281 locked crates, no vulnerabilities.
- First clean-clone attempt failed only because `/tmp` tmpfs ran out of space while linking a fresh 2.4 GB target; rerun with `CARGO_TARGET_DIR=/home/shashank/mine/projects/restclientzed/target` passed.

## Blockers
- None for local Rust checks. Nightly fuzz smoke cannot run locally (no rustup/nightly/cargo-fuzz/C++ compiler); CI covers it.

## Unverified
- WASM build (`wasm32-wasip2` target missing), Zed dev-extension install/UI behaviour, GitHub Actions execution.
- Real proxy server, real remote TLS endpoint, Zed task execution.
- `allowExternalFiles` is documented but not wired; file includes currently reject every workspace escape.

## Notes for next agent
- `crates/restclient-cli/tests/cli_e2e.rs` spawns `env!("CARGO_BIN_EXE_restclient")` via `spawn_blocking`; reuse that pattern for future CLI tests.
- CLI modules use `pub(crate)` because binary crates trigger `unreachable_pub` on `pub`; workspace lints deny clippy warnings.
- fmt/clippy: `/tmp/opencode/rust-tools/usr/bin`; cargo-deny: `/tmp/opencode/cargo-deny/cargo-deny-0.22.2-x86_64-unknown-linux-musl`; cargo-audit: `/tmp/opencode/cargo-audit/cargo-audit-x86_64-unknown-linux-musl-v0.23.0`.
- Language name must be exactly `HTTP (REST Client)` (D-004); repository URL is still a placeholder (OQ-006).
