# STATE (keep under 60 lines; overwrite fields, don't append history)
Last updated: 2026-11-27T21:27:14Z by OpenCode Agent
Current milestone: M4 - HTTP executor + CLI send (M0-M3 complete; tags `m0-done`…`m3-done`)
Current task: M4-T9 - CLI end-to-end tests (done; next M4-GATE)
Last green commit: current HEAD (M4-T9; verified before the commit)
Baseline: green for all locally runnable checks; wasm + Zed UI + nightly fuzz smoke unverified locally

## Current task plan (M4-T9, all done)
- Added `crates/restclient-cli/tests/cli_e2e.rs` with 6 tests that spawn the built `restclient` binary against wiremock.
- Covered `send --line`, `--name`, `--all`, `--format pretty|raw|json`, `--env`, stdout and `--output` (single file and directory).
- Verified the exact tasks.json argv shape (`send "$ZED_FILE" --line "$ZED_ROW"` with an absolute file and 1-based row).
- Verified `check` exits 3 on diagnostics, `--fail-on-http-error` exits 4, and cURL output masks URL/header secrets.

## Completed milestones / tasks
- M0/M1/M2/M3 gates: done, tagged `m0-done`, `m1-done`, `m2-done`, `m3-done`.
- M4-T0 `47448e2`, T1 `fb22e67`, T2 `d06f11b`, T3 `ef911a3`, T4 `b348538`, T5 `b8cbfb6`, T6 `9ce44cf`, T7 `5913353`, T8 `ca4203d`, T9 is current HEAD.
- Next: M4-GATE — clean-clone verification, CHANGELOG/ARCHITECTURE refresh, local `m4-done` tag.

## Last verification (actual results, 2026-11-28, M4-T9)
- `cargo check --workspace --all-targets` → clean.
- `cargo fmt --all -- --check` → clean.
- `cargo clippy --workspace --all-targets -- -D warnings` → clean.
- `cargo test --workspace` → 0 failed (19 CLI unit + 6 CLI e2e + 54 core unit + 4 core proptest + 35 http unit + 11 transport integration + 5 format integration + 3 curl integration + 64 syntax + 3 snapshot + 2 syntax proptest + 1 boundary).
- `cargo doc --workspace --no-deps` → clean.
- `cargo test --workspace --doc` → green (pre-existing cdylib doc-test warning for `restclient-ext` only).
- `cargo deny check` and `cargo deny --manifest-path fuzz/Cargo.toml check` → advisories/bans/licenses/sources ok (pre-existing allow-list warnings only).
- `cargo audit` → 1571 advisories, 271 locked crates, no vulnerabilities.

## Blockers
- None for local Rust checks. Nightly fuzz smoke cannot run locally (no rustup/nightly/cargo-fuzz/C++ compiler); CI covers it.

## Unverified
- WASM build (`wasm32-wasip2` target missing), Zed dev-extension install/UI behaviour, GitHub Actions execution.
- `allowExternalFiles` is documented but not wired; file includes currently reject every workspace escape.
- CLI e2e tests use wiremock locally; real proxy/TLS endpoints and Zed task execution are not exercised here.

## Notes for next agent
- `restclient` binary lives at `target/debug/restclient`; `main.rs` maps command results to documented exit codes.
- `crates/restclient-cli/tests/cli_e2e.rs` spawns `env!("CARGO_BIN_EXE_restclient")` via `spawn_blocking`; reuse that pattern for future CLI tests.
- CLI modules use `pub(crate)` because binary crates trigger `unreachable_pub` on `pub`; workspace lints deny clippy warnings.
- fmt/clippy: `/tmp/opencode/rust-tools/usr/bin`; cargo-deny: `/tmp/opencode/cargo-deny/cargo-deny-0.22.2-x86_64-unknown-linux-musl`; cargo-audit: `/tmp/opencode/cargo-audit/cargo-audit-x86_64-unknown-linux-musl-v0.23.0`.
- Language name must be exactly `HTTP (REST Client)` (D-004); repository URL is still a placeholder (OQ-006).
