# STATE (keep under 60 lines; overwrite fields, don't append history)
Last updated: 2026-11-28T06:20:00Z by OpenCode Agent
Current milestone: M4 - HTTP executor + CLI send (M0-M3 complete; tags `m0-done`…`m3-done`)
Current task: M4-T2 - Pure HTTP model types (done; next M4-T3)
Last green commit: current HEAD (M4-T2; verified before the commit)
Baseline: green for all locally runnable checks; wasm + Zed UI + nightly fuzz smoke unverified locally

## Current task plan (M4-T2, all done)
- Added `Header`, `PreparedRequest`, `ProxyConfig`, `SendOptions`, `Timing` and `RawResponse`; manual `Debug` redacts sensitive headers and cookies.
- Added typed `SendError`/`SendErrorKind` covering DNS, connect, TLS, timeout, cancellation, body cap, redirects, headers, proxy and I/O.
- Added `CookieJar` over `cookie_store` with `Set-Cookie` recording, request header building, clear, JSON round-trip and redacted `Debug`.
- Updated TASKS/ARCHITECTURE/CHANGELOG; check, fmt, clippy `-D warnings` and workspace tests (11 new http tests) are green.

## Completed milestones / tasks
- M0/M1/M2/M3 gates: done, tagged `m0-done`, `m1-done`, `m2-done`, `m3-done`.
- M4-T0 `47448e2`, T1 `fb22e67`, T2 is current HEAD.
- Next: M4-T3 — async `Transport` trait with `async_trait`, a mock implementation, cancellation via `CancellationToken` and body-size cap enforcement.

## Last verification (actual results, 2026-11-28, M4-T2)
- `cargo check --workspace --all-targets` → clean.
- `cargo fmt --all -- --check` → clean.
- `cargo clippy --workspace --all-targets -- -D warnings` → clean.
- `cargo test --workspace` → 0 failed (54 core unit + 4 core proptest + 11 http + 64 syntax + 3 snapshot + 2 syntax proptest + 1 boundary).
- Note: reqwest/rustls are pinned but not yet compiled because no crate uses them; compile is exercised in M4-T4.

## Blockers
- None for local Rust checks. Nightly fuzz smoke cannot run locally (no rustup/nightly/cargo-fuzz/C++ compiler); CI covers it.

## Unverified
- WASM build (`wasm32-wasip2` target missing), Zed dev-extension install/UI behaviour, GitHub Actions execution.
- reqwest/rustls runtime behaviour until M4-T4; cookie JSON persistence uses `cookie_store::serde::json` (non-deprecated API) and was verified by round-trip test.

## Notes for next agent
- fmt/clippy: `/tmp/opencode/rust-tools/usr/bin`; cargo-deny: `/tmp/opencode/cargo-deny/cargo-deny-0.22.2-x86_64-unknown-linux-musl`; cargo-audit: `/tmp/opencode/cargo-audit/cargo-audit-x86_64-unknown-linux-musl-v0.23.0`.
- Test modules that use `expect()`/`panic!` need `#[allow(clippy::expect_used)]`/`#[allow(clippy::panic)]` with a comment, matching existing crates.
- Language name must be exactly `HTTP (REST Client)` (D-004); repository URL is still a placeholder (OQ-006).
