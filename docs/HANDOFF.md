# HANDOFF
Updated: 2026-11-28T06:20:00Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: current HEAD (M4-T2)

## Where we are
Milestone: M4 - HTTP executor + CLI send   Task: M4-T2 - Pure HTTP model types   Status: done
M0-M3 gates are closed with local tags; M4 tasks T0-T2 are ticked. Next step is M4-T3.

## What I just did (facts only)
- Expanded M4 into nine tasks plus gate in `docs/TASKS.md` (`47448e2`).
- Verified and pinned all M4 HTTP/CLI dependencies from crates.io, chose reqwest `rustls-no-provider` + rustls `ring`, added ISC to `deny.toml` and recorded D-048 (`fb22e67`).
- Added pure HTTP model types, typed `SendError`/`SendErrorKind` and `CookieJar` to `restclient-http` with 11 unit tests; redacted `Debug` prevents secret leakage (current HEAD).
- Updated `docs/TASKS.md`, `docs/STATE.md`, `docs/ARCHITECTURE.md` and `CHANGELOG.md`; full local check/fmt/clippy/tests green.

## Half-finished / uncommitted
- None; tree is clean at the M4-T2 commit.

## Next 3 steps (concrete, in order)
1. M4-T3: add `#[async_trait]` `Transport` trait, a `MockTransport` with scripted responses, cancellation via `tokio_util::sync::CancellationToken`, and body-cap truncation helpers; write unit tests through the mock.
2. M4-T4: implement `ReqwestTransport` with rustls/ring provider install, decompression, proxy, TLS and timeout policy; add wiremock integration tests.
3. M4-T5: build request preparation from the parsed AST via `Resolver` (templates, auth, bodies, file includes) and keep committing one task at a time.

## Gotchas learned this session
- reqwest's default `rustls` feature selects aws-lc-rs (CMake + C++); `rustls-no-provider` plus `rustls::crypto::ring::default_provider().install_default()` avoids that and works with the local `cc`/`gcc` toolchain.
- `cookie_store::CookieStore::save_json`/`load_json` are deprecated; use `cookie_store::serde::json::{save_incl_expired_and_nonpersistent, load_all}` to preserve session cookies.
- Clippy `missing_errors_doc` requires `# Errors` sections on public `Result`-returning functions; test modules with `expect()`/`panic!` need explicit `#[allow(...)]` attributes.

## Unverified / assumptions
- reqwest/rustls compile and runtime behaviour: not yet used by any crate; M4-T4 will exercise it.
- 60-second nightly fuzz smoke, WASM build, Zed UI and GitHub Actions execution remain CI-only locally.

## Open questions for the human
- OQ-006: real repository URL (placeholder remains before publishing).
- OQ-007: optional dedicated security contact for `docs/SECURITY.md`.

## State of the build
cargo check: pass  clippy: pass  fmt: pass  tests: workspace suite green (54 core unit + 4 core proptest + 11 http + 64 syntax + 3 snapshot + 2 syntax proptest + 1 boundary)  wasm build: fail locally (target missing)  deny: pass  audit: pass  fuzz smoke: CI only
