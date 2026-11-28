# HANDOFF
Updated: 2026-11-28T12:00:00Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: current HEAD (M8-T1)

## Where we are
Milestone: M8 - Completion/hover/navigation/code actions   Task: M8-T2 - variable and request-path completion   Status: not started
M0-M7 gates are closed and tagged locally (`m0-done`…`m7-done`); no push. M8-T1 is committed.

## What I just did (facts only)
- Added `crates/restclient-lsp/src/completion.rs` (D-072): pure method/header/value tables, a line classifier and prefix filtering; `TextEdit` ranges go through `LineIndex` so UTF-16 positions stay correct after emoji.
- `base_capabilities()` now advertises `{`, `$`, `.`, ` `, `:`; `Backend::completion` returns `Ok(None)` for unopened documents. Capability and full-execution transcript assertions in `tests/full_execution.rs` were updated.
- Added 5 unit tests and `tests/completion.rs` golden transcript (triggers, method/header/value items, kinds, details and ranges). Workspace check, fmt `--check`, clippy `-D warnings` and tests (324 passed, 0 failed) are green.
- README limitation, ARCHITECTURE status, CHANGELOG, TASKS/DECISIONS/STATE/HANDOFF updated. No new dependencies or `unsafe`.

## Half-finished / uncommitted
- None, tree clean.

## Next 3 steps (concrete, in order)
1. M8-T2: add file/env/system variable and `@name` request-path completions with masked labels; add criterion p95 benchmark on a 5k-line document and snapshot the completion lists.
2. M8-T3: implement hover for variables (masked), headers, system variables and named-request response previews with golden/snapshots.
3. M8-T4: add definition/references/rename (prepare: true) for file variables and `@name`, all ranges via `LineIndex`.

## Gotchas learned this session
- `LineIndex::position_to_byte` takes a syntax `Position`; convert LSP positions with `position::from_lsp_position` before calling it.
- An empty prefix must not be treated as a method prefix: guard `head.is_empty()` before `starts_with` checks, otherwise header lines at column 0 are classified as methods.
- Clippy pedantic in this workspace rejects manual char comparisons (`rfind([' ', '\\t'])`), `assert!(x.is_empty())` and manual let-else even in tests.
- `CompletionResponse::List` wraps a `CompletionList` struct; its items are at `.items`, not directly iterable.
- `/tmp` is a 7.7G tmpfs: use `CARGO_TARGET_DIR` under `/home` for clean-clone runs.

## Unverified / assumptions
- WASM build (`wasm32-wasip2` target missing), Zed dev-extension install/UI, GitHub Actions execution, `cross` cross-compilation and a real release download remain CI-only.
- Nightly fuzz smoke (no nightly/cargo-fuzz/C++ compiler locally); real proxy/TLS endpoints.
- OQ-006: automatic install uses the placeholder repository `example/restclientzed` and cannot succeed until the real URL/repo is supplied; PATH/binary.path overrides work.
- The completion line classifier is heuristic for body lines without a `###` separator; such positions fall back to header-name completions.
- `NativeSystemProvider::local_offset_seconds` returns 0 (UTC), so `$localDatetime` follows UTC until a timezone source is pinned.
- Diagnostics still use an empty environment set; execution uses settings-backed environments and dotenv.
- Reopening a cached response writes a new `.httpresp` file rather than reusing the original path (D-062).
- `window/workDoneProgress/cancel` notifications are unhandled; cancellation is via the `restclient.cancel {id}` lens/command (D-064).

## Open questions for the human
- OQ-006: real repository URL placeholder remains in manifests/CHANGELOG links and now blocks automatic LSP download.
- OQ-007: optional dedicated security contact for `docs/SECURITY.md`.

## State of the build
cargo check: pass  clippy: pass  fmt: pass  tests: workspace suite green (324 passed, 0 failed; 46 LSP unit + 44 LSP integration/protocol + 27 extension tests)  wasm build: fail locally (target missing)  deny: pass (root + fuzz, M7-GATE clean clone)  audit: pass (306 locked crates, no vulnerabilities, M7-GATE retry)  fuzz smoke: CI only
