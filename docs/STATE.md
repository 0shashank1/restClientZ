# STATE (keep under 60 lines; overwrite fields, don't append history)
Last updated: 2026-11-27T21:29:00Z by OpenCode Agent
Current milestone: M4 - HTTP executor + CLI send (GATE DONE; M0-M3 tagged `m0-done`…`m3-done`)
Current task: M4-GATE - done; next M5-TN expansion (do not start M5 without its docs(tasks) commit)
Last green commit: current HEAD (M4-GATE; clean-clone verified at 60d946f)
Baseline: green for all locally runnable checks; wasm + Zed UI + GitHub Actions + nightly fuzz smoke unverified locally

## Current task plan (M4-GATE, all done)
- Confirmed M4-T0…T9 ticked; 6 wiremock CLI e2e tests pass at `60d946f`, including tasks.json-style absolute path + 1-based `$ZED_ROW` argv.
- Verified redaction via HTTP formatter/cURL snapshots and CLI e2e assertions; response files contain masked sensitive headers and cURL output masks URL/header/body secrets.
- Ran the full suite from a clean `git clone .`; recorded evidence in TASKS.md and CHANGELOG.
- Refreshed ARCHITECTURE/HANDOFF and prepared local `m4-done` tag after the gate commit.

## Completed milestones / tasks
- M0/M1/M2/M3 gates: done, tagged `m0-done`, `m1-done`, `m2-done`, `m3-done`.
- M4: T0 `47448e2`, T1 `fb22e67`, T2 `d06f11b`, T3 `ef911a3`, T4 `b348538`, T5 `b8cbfb6`, T6 `9ce44cf`, T7 `5913353`, T8 `ca4203d`, T9 `60d946f`, GATE at current HEAD; tagged `m4-done`.
- Next: M5-TN — expand M5 from `prompt.md` §11 in a `docs(tasks)` commit before starting M5.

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
