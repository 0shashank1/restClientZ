# HANDOFF
Updated: 2026-11-28T09:05:00Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: current HEAD (M6-T5)

## Where we are
Milestone: M6 - LSP execution   Task: M6-T5 - executeCommand dispatch   Status: done
M0-M5 gates are closed and tagged locally (`m0-done`…`m5-done`). M6-T0…T5 are done; next task is M6-T6 (`ResponsePresenter` document strategy).

## What I just did (facts only)
- Added `dispatch.rs`: typed `CommandRequest`/`Selector`, validation of the five lens argument shapes, and fixed `-32601`/`-32602` errors with no echoed values (D-061).
- `Backend::execute_command` spawns sends through `ExecutionService` off-loop, dispatches cancel, returns redacted `to_curl` output as the command result, and reports cached responses as `{id, found, status}`.
- Test transcripts can inject a `SharedTransport` (`Transcript::start_with_transport`) and expose the live `ExecutionService`; 5 new transcripts and 5 unit tests cover the full dispatch surface.
- Full workspace check, fmt `--check`, clippy `-D warnings`, tests, `deny check` and `audit` are green.

## Half-finished / uncommitted
- No half-done feature work. M6-T6 and later M6 tasks are not started.

## Next 3 steps (concrete, in order)
1. M6-T6: add a `ResponsePresenter` trait and `.httpresp` writer under `responseDir` with `<name-or-line>-<timestamp>` filenames, last-N rotation, `format_httpresp` layout and secret-safe output; call `window/showDocument` (`external: false`, `takeFocus: true`, D-008) from `openLastResponse` and after sends.
2. M6-T7: wrap sends in `window/workDoneProgress` create/update/end and emit the final `window/showMessage` summary; `presentation=message` skips document opening.
3. Keep one task per commit with the full AGENTS.md §5 verification suite.

## Gotchas learned this session
- LSP lenses send 1-based `line` but `requestIndex` is 0-based; the second request in `### one\nGET ...\n\n### two\nGET ...` is line 5, not line 4.
- `RequestPreparer` is not `Clone`, so `sendAll` builds a fresh preparer per request through `Backend::preparer_for` (consistent with D-059).
- Clippy denies `similar_names` (`preparer` vs `prepared`), `manual_let_else` for slice destructuring, and `needless_pass_by_value` for the error mapper; use `prepared_curl`, `let [Value::Object(object)] = ... else`, and `&ExecutionError`.
- `LspService::new` takes `FnOnce(Client)`, so an `Option<SharedTransport>` can be moved into the initializer; `map_or_else` cannot move `Client` into both closures — use `match`.
- `json!` borrows its values, so an `id` used in both a result and a later assertion does not need a clone.

## Unverified / assumptions
- WASM build (`wasm32-wasip2` target missing), Zed dev-extension install/UI behaviour, GitHub Actions execution.
- Nightly fuzz smoke (no nightly/cargo-fuzz/C++ compiler locally); real proxy/TLS endpoints.
- `NativeSystemProvider::local_offset_seconds` returns 0 (UTC), so `$localDatetime` follows UTC until a timezone source is pinned.
- Diagnostics still use an empty environment set; execution uses settings-backed environments and dotenv.
- Zed may not surface `executeCommand` results; copy-as-cURL currently returns the redacted command as the JSON-RPC result instead of `window/showDocument`/`showMessage` (D-061).

## Open questions for the human
- OQ-006: real repository URL placeholder remains in manifests/CHANGELOG links.
- OQ-007: optional dedicated security contact for `docs/SECURITY.md`.

## State of the build
cargo check: pass  clippy: pass  fmt: pass  tests: workspace suite green (37 LSP unit + 5 execute-command transcripts + all other crates)  wasm build: fail locally (target missing)  deny: pass (root)  audit: pass (300 locked crates, no vulnerabilities)  fuzz smoke: CI only
