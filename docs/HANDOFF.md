# HANDOFF
Updated: 2026-11-28T12:50:00Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: current HEAD (M8-T2)

## Where we are
Milestone: M8 - Completion/hover/navigation/code actions   Task: M8-T3 - hover   Status: not started
M0-M7 gates are closed and tagged locally (`m0-done`…`m7-done`); no push. M8-T2 is committed.

## What I just did (facts only)
- Added `SYSTEM_VARIABLES` to `restclient-core` and `Settings/Store::visible_variable_names()` (active environment + `$shared` keys only, no values), documented in D-073.
- Extended `completion.rs` with `CompletionVariables` (line-based name scanner), unclosed-`{{` detection, file/env/system/`@name` request-path items, stable dedupe, `}}` insertion only when absent and UTF-16 edit ranges.
- Added six completion unit tests, three `insta` snapshots, a golden transcript with secret-valued settings (asserts no leak), and `benches/completion_bench.rs` plus a 100-sample p95 test on 5k lines.
- check/fmt/clippy/tests (335 passed, 0 failed), root + fuzz deny and audit green; criterion `--quick` ~180 µs p95. README/ARCHITECTURE/CHANGELOG/TASKS/DECISIONS/STATE/HANDOFF updated.

## Half-finished / uncommitted
- None, tree clean.

## Next 3 steps (concrete, in order)
1. M8-T3: implement hover for resolved variables (values masked), common headers, system variables and named-request response previews; add golden transcript + snapshots.
2. M8-T4: add definition/references/rename (prepare: true) for file variables and `@name`, with UTF-16 ranges via `LineIndex`.
3. M8-T5: add code actions for send/cURL/cancel/open-response, environment switching and extract-to-file-variable.

## Gotchas learned this session
- `Range` is `Copy` in `ls-types`: cloning it trips clippy `clone_on_copy`.
- Edition 2021 forbids `if let … && let …` chains; nested `if let` blocks are required.
- Insta snapshots are created with `INSTA_UPDATE=always cargo test …`; committed files live in `tests/snapshots/`.
- Criterion 0.8.2 supports `--quick`; `iter_custom` can print a p95 while Criterion analyzes total elapsed time.
- cargo-deny/cargo-audit binaries live inside their version-named directories under `/tmp/opencode`, not at the directory path itself.
- `/tmp` is a 7.7G tmpfs: use `CARGO_TARGET_DIR` under `/home` for clean-clone runs.

## Unverified / assumptions
- WASM build (`wasm32-wasip2` target missing), Zed dev-extension install/UI, GitHub Actions execution, `cross` cross-compilation and a real release download remain CI-only.
- Nightly fuzz smoke (no nightly/cargo-fuzz/C++ compiler locally); real proxy/TLS endpoints.
- OQ-006: automatic install uses the placeholder repository `example/restclientzed` and cannot succeed until the real URL/repo is supplied; PATH/binary.path overrides work.
- The declaration scanner is line-based: names in unusual body positions are still offered, but parser diagnostics remain the authority for validity.
- `NativeSystemProvider::local_offset_seconds` returns 0 (UTC), so `$localDatetime` follows UTC until a timezone source is pinned.
- Diagnostics still use an empty environment set; execution uses settings-backed environments and dotenv.
- Reopening a cached response writes a new `.httpresp` file rather than reusing the original path (D-062).
- `window/workDoneProgress/cancel` notifications are unhandled; cancellation is via the `restclient.cancel {id}` lens/command (D-064).

## Open questions for the human
- OQ-006: real repository URL placeholder remains in manifests/CHANGELOG links and now blocks automatic LSP download.
- OQ-007: optional dedicated security contact for `docs/SECURITY.md`.

## State of the build
cargo check: pass  clippy: pass  fmt: pass  tests: workspace suite green (335 passed, 0 failed; 52 LSP unit + 48 LSP integration/protocol + 27 extension tests)  wasm build: fail locally (target missing)  deny: pass (root + fuzz, M8-T2)  audit: pass (306 locked crates, 1571 advisories, M8-T2)  fuzz smoke: CI only
