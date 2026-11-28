# HANDOFF
Updated: 2026-11-28T06:25:00Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: current HEAD (M5-T2)

## Where we are
Milestone: M5 - LSP base   Task: M5-T2 - server skeleton   Status: done
M0-M4 gates are closed and tagged. M5-T0/T1/T2 are done; next step is M5-T3.

## What I just did (facts only)
- Replaced the dependency spike with `Backend` (`crates/restclient-lsp/src/server.rs`) implementing `initialize` and `shutdown`, plus `base_capabilities()` in `lib.rs`.
- Added a tokio stdio binary in `main.rs`; `Server::serve` returns `()`, so it is awaited without `?`.
- Added `logging.rs`: `RESTCLIENT_LOG` feeds an `EnvFilter` (default `info`), and the subscriber writer is always `std::io::stderr`.
- Resolved `ls-types 0.0.6`'s `InitializeResult.offset_encoding` field by setting it to `None` (UTF-16 default); recorded this fact in D-054.
- Added reusable JSON-RPC framing in `crates/restclient-lsp/tests/common/mod.rs` and a passing `tests/initialize.rs` transcript (initialize → initialized → shutdown → exit).
- Full workspace check, fmt, clippy `-D warnings`, tests, `deny check` and `audit` are green (300 locked crates, no vulnerabilities).

## Half-finished / uncommitted
- No half-done feature work. Document state, diagnostics, symbols and folding are not implemented yet.

## Next 3 steps (concrete, in order)
1. M5-T3: implement the versioned document store with incremental UTF-16-aware `didOpen`/`didChange`/`didClose` and unit tests.
2. M5-T4: publish debounced syntax/resolver diagnostics with stale-version suppression and `didClose` clearing.
3. Continue M5-T5…T7 in order, verifying and committing each task separately.

## Gotchas learned this session
- `tokio::io::stdin()`/`stdout()` require the `io-std` feature, added to `restclient-lsp`'s crate-level tokio features.
- `Server::serve(service).await` returns `()`, not `Result`.
- The resolved `ls-types 0.0.6` has `offset_encoding` enabled by tower-lsp-server's `proposed` feature; leaving it out fails to compile.
- `tracing_subscriber::util::SubscriberInitExt::try_init()` returns `Box<dyn Error + Send + Sync>`, which cannot be used with `anyhow::Context`; use `map_err(anyhow::anyhow!)`.
- Clippy `unused_async_trait_impl` fires on trivial `LanguageServer` methods; allow it locally on the impl with a comment.

## Unverified / assumptions
- Malformed JSON handling and stdout purity are asserted only by unit inspection so far; M5-T7 will add explicit transcript assertions.
- No document store, diagnostics, symbols or folding implementation exists yet.
- WASM build, Zed UI, GitHub Actions, nightly fuzz smoke and real proxy/TLS endpoints remain CI-only locally.

## Open questions for the human
- OQ-006: real repository URL (placeholder remains before publishing).
- OQ-007: optional dedicated security contact for `docs/SECURITY.md`.

## State of the build
cargo check: pass  clippy: pass  fmt: pass  tests: workspace suite green (19 CLI unit + 6 CLI e2e + 54 core unit + 4 core proptest + 35 http unit + 11 transport integration + 5 format integration + 3 curl integration + 64 syntax + 3 snapshot + 2 syntax proptest + 1 boundary + 2 LSP unit + 1 LSP initialize transcript)  wasm build: fail locally (target missing)  deny: pass  audit: pass (300 locked crates, no vulnerabilities)  fuzz smoke: CI only
