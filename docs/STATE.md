# STATE (keep under 60 lines; overwrite fields, don't append history)
Last updated: 2026-11-28T06:35:00Z by OpenCode Agent
Current milestone: M4 - HTTP executor + CLI send (M0-M3 complete; tags `m0-done`…`m3-done`)
Current task: M4-T3 - Transport seam and mock (done; next M4-T4)
Last green commit: current HEAD (M4-T3; verified before the commit)
Baseline: green for all locally runnable checks; wasm + Zed UI + nightly fuzz smoke unverified locally

## Current task plan (M4-T3, all done)
- Added object-safe `#[async_trait] Transport` taking a `CancellationToken`, with `SharedTransport = Arc<dyn Transport>`.
- Added `MockTransport` with FIFO scripted responses/errors and a received-request log; no panics or `expect()` in library code.
- Added `cancelled` helper and `enforce_body_limit` truncation shared by mock and future real transport.
- Updated TASKS/ARCHITECTURE/CHANGELOG; check/fmt/clippy/tests green with 18 http tests.

## Completed milestones / tasks
- M0/M1/M2/M3 gates: done, tagged `m0-done`, `m1-done`, `m2-done`, `m3-done`.
- M4-T0 `47448e2`, T1 `fb22e67`, T2 `d06f11b`, T3 is current HEAD.
- Next: M4-T4 — real `ReqwestTransport` with rustls/ring, decompression, proxy, TLS/timeout policy and wiremock integration tests.

## Last verification (actual results, 2026-11-28, M4-T3)
- `cargo check --workspace --all-targets` → clean.
- `cargo fmt --all -- --check` → clean.
- `cargo clippy --workspace --all-targets -- -D warnings` → clean.
- `cargo test --workspace` → 0 failed (54 core unit + 4 core proptest + 18 http + 64 syntax + 3 snapshot + 2 syntax proptest + 1 boundary).
- Note: reqwest/rustls still unused, so not compiled yet; M4-T4 exercises them.

## Blockers
- None for local Rust checks. Nightly fuzz smoke cannot run locally (no rustup/nightly/cargo-fuzz/C++ compiler); CI covers it.

## Unverified
- WASM build (`wasm32-wasip2` target missing), Zed dev-extension install/UI behaviour, GitHub Actions execution.
- reqwest/rustls runtime behaviour until M4-T4.

## Notes for next agent
- fmt/clippy: `/tmp/opencode/rust-tools/usr/bin`; cargo-deny: `/tmp/opencode/cargo-deny/cargo-deny-0.22.2-x86_64-unknown-linux-musl`; cargo-audit: `/tmp/opencode/cargo-audit/cargo-audit-x86_64-unknown-linux-musl-v0.23.0`.
- Mock `Mutex` poisoning is handled by `if let Ok(...)`, not `expect()`, to satisfy `clippy::expect_used` in library code.
- Install the rustls ring provider once before building any reqwest Client; ignore the "already installed" error.
- Language name must be exactly `HTTP (REST Client)` (D-004); repository URL is still a placeholder (OQ-006).
