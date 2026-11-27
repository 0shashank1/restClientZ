# STATE (keep under 60 lines; overwrite fields, don't append history)
Last updated: 2026-11-27T21:24:28Z by OpenCode Agent
Current milestone: M4 - HTTP executor + CLI send (M0-M3 complete; tags `m0-done`…`m3-done`)
Current task: M4-T8 - CLI command structure (done; next M4-T9)
Last green commit: current HEAD (M4-T8; verified before the commit)
Baseline: green for all locally runnable checks; wasm + Zed UI + nightly fuzz smoke unverified locally

## Current task plan (M4-T8, all done)
- Added `clap` CLI with `send`, `curl`, `check`, `envs`, all §5.5 flags and stable exit codes 0/1/2/3/4 (D-053).
- Environment loading merges Zed settings → `.zed/restclient.env.json` → `.env`; `--env` overrides `activeEnvironment`; `--settings PATH` is supported.
- `--line` is 1-based for direct `$ZED_ROW` pass-through; `--name` and `--all` select requests; `--output` writes one file or a directory of `.httpresp` files.
- 19 unit tests cover argv parsing/conflicts, settings shapes, dotenv/merge precedence, system provider and selection; manual local-server smoke verified runtime behaviour and exit codes 3/4.

## Completed milestones / tasks
- M0/M1/M2/M3 gates: done, tagged `m0-done`, `m1-done`, `m2-done`, `m3-done`.
- M4-T0 `47448e2`, T1 `fb22e67`, T2 `d06f11b`, T3 `ef911a3`, T4 `b348538`, T5 `b8cbfb6`, T6 `9ce44cf`, T7 `5913353`, T8 is current HEAD.
- Next: M4-T9 — CLI end-to-end integration tests vs a local server (tasks.json invocation, `check` exit status).

## Last verification (actual results, 2026-11-28, M4-T8)
- `cargo check --workspace --all-targets` → clean.
- `cargo fmt --all -- --check` → clean.
- `cargo clippy --workspace --all-targets -- -D warnings` → clean.
- `cargo test --workspace` → 0 failed (19 CLI unit + 54 core unit + 4 core proptest + 35 http unit + 11 transport integration + 5 format integration + 3 curl integration + 64 syntax + 3 snapshot + 2 syntax proptest + 1 boundary).
- `cargo doc --workspace --no-deps` → clean.
- `cargo test --workspace --doc` → green (pre-existing cdylib doc-test warning for `restclient-ext` only).
- `cargo deny check` and `cargo deny --manifest-path fuzz/Cargo.toml check` → advisories/bans/licenses/sources ok (pre-existing allow-list warnings only).
- `cargo audit` → 1571 advisories, 271 locked crates, no vulnerabilities.

## Blockers
- None for local Rust checks. Nightly fuzz smoke cannot run locally (no rustup/nightly/cargo-fuzz/C++ compiler); CI covers it.

## Unverified
- WASM build (`wasm32-wasip2` target missing), Zed dev-extension install/UI behaviour, GitHub Actions execution.
- `allowExternalFiles` is documented but not wired; file includes currently reject every workspace escape.
- CLI runtime smoke used `python3 -m http.server`, not the final automated integration suite (M4-T9).

## Notes for next agent
- `restclient` binary lives at `target/debug/restclient`; `main.rs` maps command results to documented exit codes.
- `commands::select_requests` is pure and already unit tested; reuse it for M4-T9 integration scenarios.
- CLI modules use `pub(crate)` because binary crates trigger `unreachable_pub` on `pub`; workspace lints deny clippy warnings.
- fmt/clippy: `/tmp/opencode/rust-tools/usr/bin`; cargo-deny: `/tmp/opencode/cargo-deny/cargo-deny-0.22.2-x86_64-unknown-linux-musl`; cargo-audit: `/tmp/opencode/cargo-audit/cargo-audit-x86_64-unknown-linux-musl-v0.23.0`.
- Language name must be exactly `HTTP (REST Client)` (D-004); repository URL is still a placeholder (OQ-006).
