# HANDOFF
Updated: 2026-11-28T07:55:00Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: current HEAD (M5-GATE)

## Where we are
Milestone: M5 - LSP base   Task: M5-GATE   Status: done
M0-M5 gates are closed and tagged locally (`m0-done`…`m5-done`). Next milestone is M6 - LSP execution; its tasks must be expanded and committed first.

## What I just did (facts only)
- Closed M5 with `docs/CHANGELOG.md`, `docs/ARCHITECTURE.md`, `docs/TASKS.md`, `docs/STATE.md` refreshed.
- Clean clone at `f063b92` (with `CARGO_TARGET_DIR` under the repo) passed check, fmt `--check`, clippy `-D warnings`, workspace tests (0 failed), docs, doc-tests, root + fuzz `deny check` and `cargo audit` (300 locked crates, no vulnerabilities).
- Created the local `m5-done` tag; nothing was pushed, published or submitted.

## Half-finished / uncommitted
- No half-done feature work. Tree is clean after the gate commit.

## Next 3 steps (concrete, in order)
1. Expand M6 from `prompt.md` §11 in `docs/TASKS.md` and commit as `docs(tasks): expand M6`.
2. Start the first M6 task (send from code lens / `.httpresp` presentation) after reading the relevant prompt section and existing LSP code.
3. Keep one task per commit with full verification from AGENTS.md §5.

## Gotchas learned this session
- `tower-lsp-server 0.23.0` resolves `ls-types 0.0.6`; `InitializeResult.offset_encoding` is required by the resolved struct and `None` selects UTF-16.
- `LspService::new` returns `(service, socket)`; `Server::new` must consume the `ClientSocket` so server→client notifications (diagnostics) reach the client.
- `DocumentSymbol` in `ls-types 0.0.6` still has the deprecated `deprecated` field; construct it explicitly with `#[allow(deprecated)]` and return `DocumentSymbolResponse::Nested`.
- A malformed LSP body gets `-32700` but ends the serve loop because `FramedRead` stops after a decode error (D-056); valid-but-unknown methods keep the server alive.
- Use `CARGO_TARGET_DIR` under the repo for clean-clone checks; `/tmp` tmpfs ran out of space on a fresh 2.4 GB target during M4.

## Unverified / assumptions
- WASM build (`wasm32-wasip2` target missing), Zed dev-extension install/UI behaviour, GitHub Actions execution.
- Nightly fuzz smoke (no nightly/cargo-fuzz/C++ compiler locally); real proxy/TLS endpoints.
- Diagnostics use an empty environment set; settings/environment-file variables are reported unresolved until a later milestone wires loaders. System expressions and saved-request variables are skipped (D-055).

## Open questions for the human
- OQ-006: real repository URL placeholder remains in manifests/CHANGELOG links.
- OQ-007: optional dedicated security contact for `docs/SECURITY.md`.

## State of the build
cargo check: pass  clippy: pass  fmt: pass  tests: workspace suite green (19 CLI unit + 6 CLI e2e + 54 core unit + 4 core proptest + 35 http unit + 11 transport integration + 5 format integration + 3 curl integration + 64 syntax + 3 snapshot + 2 syntax proptest + 1 boundary + 24 LSP unit + 6 LSP transcripts)  wasm build: fail locally (target missing)  deny: pass (root + fuzz)  audit: pass (300 locked crates, no vulnerabilities)  fuzz smoke: CI only
