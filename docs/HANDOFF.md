# HANDOFF
Updated: 2026-11-28T07:40:00Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: current HEAD (M5-T7)

## Where we are
Milestone: M5 - LSP base   Task: M5-T7 - transcripts   Status: done
M0-M4 gates are closed and tagged. M5-T0…T7 are done; next step is M5-GATE.

## What I just did (facts only)
- Added `tests/transcript.rs`: golden JSON for initialize → didOpen → incremental didChange → diagnostics → documentSymbol → foldingRange → shutdown/exit.
- Added `tests/malformed.rs`: `-32700` on a bad frame with a clean non-panicking exit (D-056) and `-32601` with continued service for an unknown method.
- Added `tests/stdout.rs`: spawned the real binary, confirmed stderr logs and stdout bytes only in LSP frames with no trailing output.
- Full workspace check, fmt, clippy `-D warnings`, tests, `deny check` and `audit` are green (300 locked crates, no vulnerabilities).

## Half-finished / uncommitted
- No half-done feature work; M5-GATE is not closed yet.

## Next 3 steps (concrete, in order)
1. M5-GATE: refresh CHANGELOG/ARCHITECTURE/HANDOFF, tick the gate with evidence and run a clean-clone full suite (use `CARGO_TARGET_DIR` under the repo to avoid /tmp tmpfs exhaustion).
2. Run both deny checks and audit on the clean clone, plus doc checks.
3. Create the local `m5-done` tag and update STATE.md.

## Gotchas learned this session
- `tokio::io::stdin()`/`stdout()` require the `io-std` feature, added to `restclient-lsp`'s crate-level tokio features.
- `Server::serve(service).await` returns `()`, not `Result`.
- Keep `DocumentStore` methods taking `&Params` and returning `bool` marked `#[must_use]`; otherwise clippy `needless_pass_by_value` and `unused_must_use` fire at `-D warnings`.
- The resolved `ls-types 0.0.6` has `offset_encoding` enabled by tower-lsp-server's `proposed` feature; leaving it out fails to compile.
- `tracing_subscriber::util::SubscriberInitExt::try_init()` returns `Box<dyn Error + Send + Sync>`, which cannot be used with `anyhow::Context`; use `map_err(anyhow::anyhow!)`.
- Clippy `unused_async_trait_impl` fires on trivial `LanguageServer` methods; allow it locally on the impl with a comment.

## Unverified / assumptions
- Malformed JSON handling and stdout purity are asserted only by unit inspection so far; M5-T7 will add explicit transcript assertions.
- Diagnostics use an empty environment set: variables defined only in settings/environment files are reported unresolved until a later milestone wires those loaders.
- A malformed LSP frame ends the session cleanly after `-32700` because tower-lsp-server's FramedRead stops after decode errors (D-056); clients must reconnect.
- WASM build, Zed UI, GitHub Actions, nightly fuzz smoke and real proxy/TLS endpoints remain CI-only locally.

## Open questions for the human
- OQ-006: real repository URL (placeholder remains before publishing).
- OQ-007: optional dedicated security contact for `docs/SECURITY.md`.

## State of the build
cargo check: pass  clippy: pass  fmt: pass  tests: workspace suite green (19 CLI unit + 6 CLI e2e + 54 core unit + 4 core proptest + 35 http unit + 11 transport integration + 5 format integration + 3 curl integration + 64 syntax + 3 snapshot + 2 syntax proptest + 1 boundary + 24 LSP unit + 6 LSP transcripts)  wasm build: fail locally (target missing)  deny: pass  audit: pass (300 locked crates, no vulnerabilities)  fuzz smoke: CI only
