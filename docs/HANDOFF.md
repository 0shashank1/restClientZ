# HANDOFF
Updated: 2026-11-28T06:15:00Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: current HEAD (M5-T1)

## Where we are
Milestone: M5 - LSP base   Task: M5-T1 - dependency verification/spike   Status: done
M0-M4 gates are closed and tagged. M5-T0 expanded the milestone; M5-T1 pinned/verified the stack; next step is M5-T2.

## What I just did (facts only)
- Kept the M0 pin `tower-lsp-server = "=0.23.0"` after checking docs.rs and `cargo info`: MIT OR Apache-2.0, rust-version 1.85, published 2026-10-27, default `runtime-tokio`.
- Verified `LspService::new`, `Server::new`, `ClientSocket`, `LanguageServer`, `TextDocumentSyncCapability`, `OneOf` and `FoldingRangeProviderCapability` against docs.rs/crate source, then proved them with a passing in-memory spike test.
- `cargo tree -p restclient-lsp` resolves `ls-types v0.0.6` (MIT, `cargo info`) through the server crate's `^0.0` requirement.
- Added `crates/restclient-lsp/src/lib.rs` with `base_capabilities()` and the API spike; added the `[lib]` target and existing pinned dependencies to `crates/restclient-lsp/Cargo.toml`.
- Recorded D-054 with the stack choice, alternatives, in-memory transcript approach and verification evidence.
- Full workspace check, fmt, clippy `-D warnings`, tests, `deny check` and `audit` are green (300 locked crates, no vulnerabilities).

## Half-finished / uncommitted
- No half-done feature work. The crate currently contains only the dependency/capabilities spike; the real server skeleton starts in M5-T2.

## Next 3 steps (concrete, in order)
1. M5-T2: replace the spike stub with the real `Backend`, stdio entry point, initialize/shutdown handling and `RESTCLIENT_LOG` stderr tracing.
2. M5-T3: implement the document store with incremental UTF-16-aware text sync and unit tests.
3. Continue M5-T4…T7 in order, verifying and committing each task separately.

## Gotchas learned this session
- tower-lsp-server 0.23.0 re-exports protocol types as `tower_lsp_server::ls_types`; it resolves `ls-types 0.0.6`, not the 0.0.2 shown on older docs.rs pages.
- `LanguageServerCodec` is private, so transcript tests must frame `Content-Length: N\r\n\r\n{json}` themselves.
- `Server::new(stdin, stdout, socket)` accepts any tokio `AsyncRead`/`AsyncWrite`; `tokio::io::duplex` plus `tokio::io::split` supports in-process transcript tests.
- Clippy's `unused_async_trait_impl` lint fires on trivial `LanguageServer` futures in test stubs; the current test module allows it locally.

## Unverified / assumptions
- No real LSP message transcript has been run yet; only the in-process API construction spike.
- No document store, diagnostics, symbols or folding implementation exists yet.
- WASM build, Zed UI, GitHub Actions, nightly fuzz smoke and real proxy/TLS endpoints remain CI-only locally.

## Open questions for the human
- OQ-006: real repository URL (placeholder remains before publishing).
- OQ-007: optional dedicated security contact for `docs/SECURITY.md`.

## State of the build
cargo check: pass  clippy: pass  fmt: pass  tests: workspace suite green (19 CLI unit + 6 CLI e2e + 54 core unit + 4 core proptest + 35 http unit + 11 transport integration + 5 format integration + 3 curl integration + 64 syntax + 3 snapshot + 2 syntax proptest + 1 boundary + 1 LSP spike)  wasm build: fail locally (target missing)  deny: pass  audit: pass (300 locked crates, no vulnerabilities)  fuzz smoke: CI only
