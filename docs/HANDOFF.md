# HANDOFF
Updated: 2026-11-28T06:07:12Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: current HEAD (M5-T0)

## Where we are
Milestone: M5 - LSP base   Task: M5-T0 - task expansion   Status: done
M0-M4 gates are closed and tagged. M5 is expanded into T1-T7 + gate; next step is M5-T1.

## What I just did (facts only)
- Confirmed the tree was clean at merge commit `10cf13e`; the merge of the M4 gate contains no content changes over `98b19b3`.
- Re-ran the baseline suite at `10cf13e`: check, fmt, clippy `-D warnings` and workspace tests green (0 failed).
- Read `prompt.md` §5.4/§11 and replaced the M5 placeholder with M5-T0…T7 + M5-GATE in `docs/TASKS.md`.
- Confirmed the workspace already pins `tower-lsp-server = "=0.23.0"` (verified on docs.rs: MIT OR Apache-2.0, published 2026-10-27, rust-version 1.85) and that it re-exports `ls-types 0.0.2` (MIT). Its docs show `LspService::new`, `Server::new`, `LanguageServer`, and a `ClientSocket` loopback suitable for in-memory transcript tests.
- Updated `docs/STATE.md` and this handoff for the new milestone.

## Half-finished / uncommitted
- None after the M5-T0 docs commit; no LSP code has been written yet.

## Next 3 steps (concrete, in order)
1. M5-T1: verify the exact tower-lsp-server 0.23.0 / ls-types 0.0.2 APIs and licenses needed for sync/symbols/folding/transcripts, add LSP crate dependencies, and record D-054.
2. M5-T2: implement the server skeleton (stdio, initialize/shutdown, stderr tracing).
3. Continue M5-T3…T7 in order, verifying and committing each task separately.

## Gotchas learned this session
- The workspace already pins tower-lsp-server 0.23.0 from M0; no new version choice is needed unless the spike proves it unusable.
- tower-lsp-server re-exports protocol types as `tower_lsp_server::ls_types` (not `lsp_types`); `LanguageServerCodec` is private, so transcript tests must frame `Content-Length` messages themselves or use a duplex stream with a small helper.
- `Server::new(stdin, stdout, socket)` accepts any tokio `AsyncRead`/`AsyncWrite`; `tokio::io::duplex` plus `tokio::io::split` supports in-process transcript tests.

## Unverified / assumptions
- The full LSP dependency graph has not yet been added to the workspace lockfile or checked with `cargo deny`.
- No LSP code, settings mapping or diagnostics behaviour is implemented yet.
- WASM build, Zed UI, GitHub Actions, nightly fuzz smoke and real proxy/TLS endpoints remain CI-only locally.

## Open questions for the human
- OQ-006: real repository URL (placeholder remains before publishing).
- OQ-007: optional dedicated security contact for `docs/SECURITY.md`.

## State of the build
cargo check: pass  clippy: pass  fmt: pass  tests: workspace suite green (19 CLI unit + 6 CLI e2e + 54 core unit + 4 core proptest + 35 http unit + 11 transport integration + 5 format integration + 3 curl integration + 64 syntax + 3 snapshot + 2 syntax proptest + 1 boundary)  wasm build: fail locally (target missing)  deny: not yet re-run after LSP deps  audit: last green at 281 locked crates  fuzz smoke: CI only
