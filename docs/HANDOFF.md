# HANDOFF
Updated: 2026-11-28T06:55:00Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: current HEAD (M4-T4)

## Where we are
Milestone: M4 - HTTP executor + CLI send   Task: M4-T4 - Real ReqwestTransport   Status: done
M0-M3 gates are closed with local tags; M4 tasks T0-T4 are ticked. Next step is M4-T5.

## What I just did (facts only)
- M4-T0/T1/T2/T3 were committed as `47448e2`/`fb22e67`/`d06f11b`/`ef911a3` (task split, dependency pins + D-048, pure models + jar, transport seam + mock).
- Added `crates/restclient-http/src/reqwest_transport.rs`: reqwest 0.13.5 with `rustls-no-provider` + one-time ring provider, gzip/brotli/deflate, HTTP/2, streamed body caps, proxy/exclusion policy, TLS verification default, redirect policy, connect/total/read timeouts, cancellation and a shared `CookieJar`.
- Added `SendOptions::with_*` builders because `SendOptions` is `#[non_exhaustive]`; `RawResponse.url` is now `response.url()` so redirects report the final URL.
- Added `crates/restclient-http/tests/reqwest_transport.rs` with 11 wiremock integration tests; added D-049 for direct `bytes` and dev `flate2` pins.
- Updated TASKS/DECISIONS/ARCHITECTURE/CHANGELOG/STATE; full local suite green including root+fuzz deny and audit.

## Half-finished / uncommitted
- None; tree is clean at the M4-T4 commit.

## Next 3 steps (concrete, in order)
1. M4-T5: implement request preparation from `ast::RequestBlock` through `restclient_core::Resolver` into `PreparedRequest`: interpolate URL/headers/body, Basic (`user:pass` and `user pass`) and Bearer auth, form/multipart bodies, canonicalized file includes with workspace-escape and symlink rejection, typed diagnostics for unresolved variables.
2. Add unit tests with a mock resolver/jar and snapshot fixtures; keep file I/O out of pure crates.
3. M4-T6/M4-T7: response formatting (`.httpresp`) and deterministic copy-as-cURL with redaction, then commit each separately.

## Gotchas learned this session
- `#[non_exhaustive]` structs cannot be built with struct-update syntax from integration tests; expose `with_*` builders.
- Clippy `ignored_unit_patterns` requires `()` (not `_`) for `tokio::select!` cancellation branches; `explicit_iter_loop` prefers `&headers.get_all(...)`.
- wiremock 0.6.5 uses `ResponseTemplate::new(status).set_body_string/bytes(...).insert_header(...)`, `matchers::{method, path, header}`, `Mock::given(...).and(...)`, and `MockServer::start().await`.
- `cargo deny --manifest-path fuzz/Cargo.toml check` (global flag before `check`), not `cargo deny check --manifest-path ...`.

## Unverified / assumptions
- Proxy used against a real proxy server and TLS against a real remote endpoint: only local wiremock coverage.
- 60-second nightly fuzz smoke, WASM build, Zed UI and GitHub Actions execution remain CI-only locally.

## Open questions for the human
- OQ-006: real repository URL (placeholder remains before publishing).
- OQ-007: optional dedicated security contact for `docs/SECURITY.md`.

## State of the build
cargo check: pass  clippy: pass  fmt: pass  tests: workspace suite green (54 core unit + 4 core proptest + 18 http unit + 11 http integration + 64 syntax + 3 snapshot + 2 syntax proptest + 1 boundary)  wasm build: fail locally (target missing)  deny: pass (root + fuzz)  audit: pass (271 locked crates)  fuzz smoke: CI only
