# HANDOFF
Updated: 2026-11-28T09:45:00Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: current HEAD (M7-T4)

## Where we are
Milestone: M7 - WASM binary management   Task: M7-T4 - download with checksum verification   Status: done and committed
M0-M6 gates are closed and tagged locally (`m0-done`…`m6-done`). M7-T0/T1/T2/T3 committed; next task after this commit is M7-T5 (forward LSP settings).

## What I just did (facts only)
- Added `src/install.rs` (D-069): CheckingForUpdate → platform asset selection → `SHA256SUMS` download → uncompressed archive hash → verified extraction → `make_file_executable`, `.sha256-verified` marker and stale-version cleanup. Ten failure stages map to fixed value-free messages.
- Extended `src/checksum.rs` with strict `SHA256SUMS` parsing (exact name, text/binary separators, CRLF, comments, uppercase digests; rejects malformed/duplicate/missing/mismatch) and `verify_archive`; removed the obsolete generic failure-status test from `resolve.rs`.
- Verified from Zed's host source (`wasm_host/wit/since_v0_8_0.rs`) that `GzipTar`/`Zip` extract immediately and do not retain archive bytes, hence the two-request verify-then-extract flow.
- Workspace check, fmt `--check`, clippy `-D warnings` and tests (311 passed, 0 failed) are green. No new dependencies, no `unsafe`. TASKS/DECISIONS/STATE/HANDOFF/OPEN_QUESTIONS updated.

## Half-finished / uncommitted
- None, tree clean.

## Next 3 steps (concrete, in order)
1. Commit M7-T4 as one atomic commit (`feat(ext): download verified language server [M7-T4]`).
2. M7-T5: implement `language_server_initialization_options` and `language_server_workspace_configuration` using the signatures in D-066; unit-test extraction/normalization of `lsp.restclient-lsp.settings` JSON without logging values.
3. M7-T6: add `.github/workflows/release.yml` mirroring the eight D-067 triples, SHA-pinned actions, `SHA256SUMS` generation and release upload; validate YAML locally.

## Gotchas learned this session
- Zed's `download_file` extracts `GzipTar`/`Zip` immediately, so checksum verification requires an uncompressed copy downloaded first (two requests).
- `GithubReleaseAsset` does not implement `PartialEq`; use `is_none()` in tests instead of `assert_eq!(..., None)`.
- Workspace clippy denies `manual_let_else` and `single_match_else`; use `let Ok(x) = ... else { ... }`.
- `RELEASE_TRIPLES` is test-only until `release.yml` mirrors it; workspace `dead_code = deny` rejects unused production constants.
- `/tmp` is a 7.7G tmpfs: use `CARGO_TARGET_DIR` under `/home` for clean-clone gate runs.

## Unverified / assumptions
- WASM build (`wasm32-wasip2` target missing), including `std::fs` and `sha2` under WASI; Zed dev-extension install/UI behaviour; GitHub Actions execution.
- Nightly fuzz smoke (no nightly/cargo-fuzz/C++ compiler locally); real proxy/TLS endpoints; real release download and checksum verification end-to-end.
- OQ-006: automatic install uses the placeholder repository `example/restclientzed` and cannot succeed until the real URL/repo is supplied; PATH/binary.path overrides work.
- `NativeSystemProvider::local_offset_seconds` returns 0 (UTC), so `$localDatetime` follows UTC until a timezone source is pinned.
- Diagnostics still use an empty environment set; execution uses settings-backed environments and dotenv.
- Reopening a cached response writes a new `.httpresp` file rather than reusing the original path (D-062).
- `window/workDoneProgress/cancel` notifications are unhandled; cancellation is via the `restclient.cancel {id}` lens/command (D-064).

## Open questions for the human
- OQ-006: real repository URL placeholder remains in manifests/CHANGELOG links and now blocks automatic LSP download.
- OQ-007: optional dedicated security contact for `docs/SECURITY.md`.

## State of the build
cargo check: pass  clippy: pass  fmt: pass  tests: workspace suite green (311 passed, 0 failed; 41 LSP unit + 43 LSP integration/protocol + 20 extension tests)  wasm build: fail locally (target missing)  deny: pass (root + fuzz, last run M7-T1)  audit: pass (306 locked crates, no vulnerabilities, last run M7-T1)  fuzz smoke: CI only
