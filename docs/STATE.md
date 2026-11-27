# STATE (keep under 60 lines; overwrite fields, don't append history)
Last updated: 2026-11-27T21:12:54Z by OpenCode Agent
Current milestone: M4 - HTTP executor + CLI send (M0-M3 complete; tags `m0-done`…`m3-done`)
Current task: M4-T7 - Copy-as-cURL generation (done; next M4-T8)
Last green commit: current HEAD (M4-T7; verified before the commit)
Baseline: green for all locally runnable checks; wasm + Zed UI + nightly fuzz smoke unverified locally

## Current task plan (M4-T7, all done)
- Added `restclient_http::to_curl`, a deterministic pasteable command with explicit method, quoted URL, source-order headers and `--data-binary` bodies (D-052).
- Redaction covers sensitive headers, URL passwords, secret-looking query names, JSON object fields and form fields using the core sensitivity rules; binary bodies use shell `$'...'` byte escapes.
- Added 1 unit test, 3 integration tests and 4 insta snapshots; assertions verify no copied secret values remain and repeated generation is stable.

## Completed milestones / tasks
- M0/M1/M2/M3 gates: done, tagged `m0-done`, `m1-done`, `m2-done`, `m3-done`.
- M4-T0 `47448e2`, T1 `fb22e67`, T2 `d06f11b`, T3 `ef911a3`, T4 `b348538`, T5 `b8cbfb6`, T6 `9ce44cf`, T7 is current HEAD.
- Next: M4-T8 — clap CLI commands (`send`, `curl`, `check`, `envs`) and environment loading.

## Last verification (actual results, 2026-11-28, M4-T7)
- `cargo check --workspace --all-targets` → clean.
- `cargo fmt --all -- --check` → clean.
- `cargo clippy --workspace --all-targets -- -D warnings` → clean.
- `cargo test --workspace` → 0 failed (54 core unit + 4 core proptest + 35 http unit + 11 transport integration + 5 format integration + 3 curl integration + 64 syntax + 3 snapshot + 2 syntax proptest + 1 boundary).
- `cargo doc --workspace --no-deps` → clean.
- `cargo test --workspace --doc` → green (pre-existing cdylib doc-test warning for `restclient-ext` only).
- `cargo deny check` and `cargo deny --manifest-path fuzz/Cargo.toml check` → advisories/bans/licenses/sources ok (pre-existing allow-list warnings only).
- `cargo audit` → 1571 advisories, 271 locked crates, no vulnerabilities.

## Blockers
- None for local Rust checks. Nightly fuzz smoke cannot run locally (no rustup/nightly/cargo-fuzz/C++ compiler); CI covers it.

## Unverified
- WASM build (`wasm32-wasip2` target missing), Zed dev-extension install/UI behaviour, GitHub Actions execution.
- `allowExternalFiles` is documented but not wired; file includes currently reject every workspace escape.

## Notes for next agent
- `restclient_http::to_curl(&PreparedRequest)` is the shared library entry point for CLI and future LSP copy actions.
- CURL redaction is structural: headers, URL credentials/query, JSON object fields and form fields. Raw opaque bodies and multipart part contents are not reparsed.
- fmt/clippy: `/tmp/opencode/rust-tools/usr/bin`; cargo-deny: `/tmp/opencode/cargo-deny/cargo-deny-0.22.2-x86_64-unknown-linux-musl`; cargo-audit: `/tmp/opencode/cargo-audit/cargo-audit-x86_64-unknown-linux-musl-v0.23.0`.
- Language name must be exactly `HTTP (REST Client)` (D-004); repository URL is still a placeholder (OQ-006).
