# HANDOFF
Updated: 2026-11-28T06:35:00Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: current HEAD (M5-T3)

## Where we are
Milestone: M5 - LSP base   Task: M5-T3 - document sync   Status: done
M0-M4 gates are closed and tagged. M5-T0/T1/T2/T3 are done; next step is M5-T4.

## What I just did (facts only)
- Added `DocumentStore` in `crates/restclient-lsp/src/documents.rs`: thread-safe versioned map, in-order full/incremental edits, out-of-bounds clamping, no panics on malformed ranges.
- Added `DocumentSnapshot` with text plus cloned `LineIndex`, and `position.rs` wrappers from `restclient-syntax` for byte↔UTF-16 mapping.
- Backend now handles `didOpen`/`didChange`/`didClose` through the shared store.
- Added 6 new LSP unit tests covering open/close, incremental edits, full replacement, unknown documents, emoji/CRLF edits and UTF-16 ranges.
- Full workspace check, fmt, clippy `-D warnings`, tests, `deny check` and `audit` are green (300 locked crates, no vulnerabilities).

## Half-finished / uncommitted
- No half-done feature work. Diagnostics, symbols and folding are not implemented yet.

## Next 3 steps (concrete, in order)
1. M5-T4: add debounced diagnostics from syntax + typed resolver errors, stale-version suppression and `didClose` clearing.
2. M5-T5: implement document symbols from request names/ranges.
3. Continue M5-T6/T7 in order, verifying and committing each task separately.

## Gotchas learned this session
- `tokio::io::stdin()`/`stdout()` require the `io-std` feature, added to `restclient-lsp`'s crate-level tokio features.
- `Server::serve(service).await` returns `()`, not `Result`.
- Keep `DocumentStore` methods taking `&Params` and returning `bool` marked `#[must_use]`; otherwise clippy `needless_pass_by_value` and `unused_must_use` fire at `-D warnings`.
- The resolved `ls-types 0.0.6` has `offset_encoding` enabled by tower-lsp-server's `proposed` feature; leaving it out fails to compile.
- `tracing_subscriber::util::SubscriberInitExt::try_init()` returns `Box<dyn Error + Send + Sync>`, which cannot be used with `anyhow::Context`; use `map_err(anyhow::anyhow!)`.
- Clippy `unused_async_trait_impl` fires on trivial `LanguageServer` methods; allow it locally on the impl with a comment.

## Unverified / assumptions
- Malformed JSON handling and stdout purity are asserted only by unit inspection so far; M5-T7 will add explicit transcript assertions.
- Diagnostics, symbols and folding implementations do not exist yet.
- WASM build, Zed UI, GitHub Actions, nightly fuzz smoke and real proxy/TLS endpoints remain CI-only locally.

## Open questions for the human
- OQ-006: real repository URL (placeholder remains before publishing).
- OQ-007: optional dedicated security contact for `docs/SECURITY.md`.

## State of the build
cargo check: pass  clippy: pass  fmt: pass  tests: workspace suite green (19 CLI unit + 6 CLI e2e + 54 core unit + 4 core proptest + 35 http unit + 11 transport integration + 5 format integration + 3 curl integration + 64 syntax + 3 snapshot + 2 syntax proptest + 1 boundary + 8 LSP unit + 1 LSP initialize transcript)  wasm build: fail locally (target missing)  deny: pass  audit: pass (300 locked crates, no vulnerabilities)  fuzz smoke: CI only
