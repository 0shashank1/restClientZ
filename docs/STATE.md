# STATE (keep under 60 lines; overwrite fields, don't append history)
Last updated: 2026-11-28T06:55:00Z by OpenCode Agent
Current milestone: M4 - HTTP executor + CLI send (M0-M3 complete; tags `m0-done`…`m3-done`)
Current task: M4-T4 - Real ReqwestTransport (done; next M4-T5)
Last green commit: current HEAD (M4-T4; verified before the commit)
Baseline: green for all locally runnable checks; wasm + Zed UI + nightly fuzz smoke unverified locally

## Current task plan (M4-T4, all done)
- Added `ReqwestTransport` using reqwest 0.13.5 `rustls-no-provider` + one-time `ring` provider, gzip/brotli/deflate, HTTP/2, streamed `bytes_stream` body cap and shared `CookieJar`.
- Implemented explicit system/setting proxy with host exclusions, TLS verification on by default (warn when disabled), redirect policy, connect/total/read timeouts and cooperative cancellation.
- Added `SendOptions::with_*` builders so external crates can configure non-exhaustive options; `RawResponse.url` now uses `response.url()` (final URL after redirects).
- Added 11 wiremock integration tests (status/headers/body, headers/body echo, gzip, redirects, no-redirect, timeout, cancellation, truncation, cookies, invalid input, proxy excludes) and D-049 for `bytes`/`flate2`.
- Updated TASKS/DECISIONS/ARCHITECTURE/CHANGELOG; check/fmt/clippy/tests/doc-tests/docs/deny(root+fuzz)/audit green.

## Completed milestones / tasks
- M0/M1/M2/M3 gates: done, tagged `m0-done`, `m1-done`, `m2-done`, `m3-done`.
- M4-T0 `47448e2`, T1 `fb22e67`, T2 `d06f11b`, T3 `ef911a3`, T4 is current HEAD.
- Next: M4-T5 — request preparation from parsed AST via `Resolver` into `PreparedRequest` (templates, auth, bodies, file includes).

## Last verification (actual results, 2026-11-28, M4-T4)
- `cargo check --workspace --all-targets` → clean.
- `cargo fmt --all -- --check` → clean.
- `cargo clippy --workspace --all-targets -- -D warnings` → clean.
- `cargo test --workspace` → 0 failed (54 core unit + 4 core proptest + 18 http unit + 11 http integration + 64 syntax + 3 snapshot + 2 syntax proptest + 1 boundary).
- `cargo doc --workspace --no-deps` → clean after fixing private-module intra-doc links.
- `cargo test --workspace --doc` → green (pre-existing cdylib doc-test warning for `restclient-ext` only).
- `cargo deny check` and `cargo deny --manifest-path fuzz/Cargo.toml check` → advisories/bans/licenses/sources ok (pre-existing allow-list warnings only).
- `cargo audit` → 1571 advisories, 271 locked crates, no vulnerabilities.

## Blockers
- None for local Rust checks. Nightly fuzz smoke cannot run locally (no rustup/nightly/cargo-fuzz/C++ compiler); CI covers it.

## Unverified
- WASM build (`wasm32-wasip2` target missing), Zed dev-extension install/UI behaviour, GitHub Actions execution.
- Proxy used against a real proxy server (integration test only verifies excluded hosts bypass an unreachable proxy); TLS against a real remote endpoint.

## Notes for next agent
- `SendOptions` is `#[non_exhaustive]`; use the `with_*` builder methods from other crates.
- Test modules with `expect()`/`panic!` need `#[allow(clippy::expect_used)]`/`#[allow(clippy::panic)]`; `tokio::select!` unit pattern must be `()` not `_`.
- fmt/clippy: `/tmp/opencode/rust-tools/usr/bin`; cargo-deny: `/tmp/opencode/cargo-deny/cargo-deny-0.22.2-x86_64-unknown-linux-musl`; cargo-audit: `/tmp/opencode/cargo-audit/cargo-audit-x86_64-unknown-linux-musl-v0.23.0`.
- Language name must be exactly `HTTP (REST Client)` (D-004); repository URL is still a placeholder (OQ-006).
