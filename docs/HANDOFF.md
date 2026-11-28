# HANDOFF
Updated: 2026-11-28T08:35:00Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: current HEAD (M6-T4)

## Where we are
Milestone: M6 - LSP execution   Task: M6-T4 - code lens and command capabilities   Status: done
M0-M5 gates are closed and tagged locally (`m0-done`…`m5-done`). M6-T0…T4 are done; next task is M6-T5 (`workspace/executeCommand` dispatch).

## What I just did (facts only)
- Added `commands.rs` with stable M6 ids and `request_id(uri, index)` for cancellation; capabilities now advertise exactly `restclient.send`, `sendAll`, `cancel`, `copyAsCurl` and `openLastResponse` (D-060).
- Added `code_lens.rs`: four value-free lenses per request (Send, Copy as cURL, Cancel, Open Last Response) anchored on method/target spans through `LineIndex` UTF-16 conversion.
- `Backend::code_lens` serves `textDocument/codeLens`; `resolveProvider` is false and no `data` field is needed.
- Added 4 unit tests, `tests/code_lens.rs` transcript and capability assertions in `tests/initialize.rs`. Full verification is green.

## Half-finished / uncommitted
- No half-done feature work. M6-T5 and later M6 tasks are not started.

## Next 3 steps (concrete, in order)
1. M6-T5: implement `workspace/executeCommand` for the five advertised ids, parsing the exact argument shapes from D-060 and returning typed JSON-RPC errors for bad params/unknown commands.
2. Reuse `Backend::execution()`, `preparer_for` and `restclient_http::to_curl`; do not embed parsing or settings logic in the dispatcher.
3. Keep one task per commit with the full AGENTS.md §5 verification suite.

## Gotchas learned this session
- `Range` from `ls-types 0.0.6` is `Copy`; Clippy rejects `range.clone()` in lens construction — use `*range`.
- `Command::new` takes owned `String`s and a `Option<Vec<Value>>`; one JSON object per lens argument keeps M6-T5 parsing simple.
- Zed's `$ZED_ROW` is 1-based, so Copy as cURL lenses send `line = byte_to_position(method.start).line + 1`, while Send/Open use the 0-based `requestIndex`.
- The M4 symbol test fixture's `GET /health😀 HTTP/1.1` span ends at UTF-16 column 13; use the same conversion path for lens ranges.

## Unverified / assumptions
- WASM build (`wasm32-wasip2` target missing), Zed dev-extension install/UI behaviour, GitHub Actions execution.
- Nightly fuzz smoke (no nightly/cargo-fuzz/C++ compiler locally); real proxy/TLS endpoints.
- `NativeSystemProvider::local_offset_seconds` returns 0 (UTC). `$localDatetime` follows UTC until a timezone source is pinned.
- Diagnostics still use an empty environment set; settings-backed environments are used only by execution.

## Open questions for the human
- OQ-006: real repository URL placeholder remains in manifests/CHANGELOG links.
- OQ-007: optional dedicated security contact for `docs/SECURITY.md`.

## State of the build
cargo check: pass  clippy: pass  fmt: pass  tests: workspace suite green (32 LSP unit + 12 settings + 6 execution + 2 runtime + 11 protocol/transcript tests, plus all other crates)  wasm build: fail locally (target missing)  deny: pass (root)  audit: pass (300 locked crates, no vulnerabilities)  fuzz smoke: CI only
