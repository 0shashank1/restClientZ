# HANDOFF
Updated: 2026-11-28T10:00:00Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: current HEAD (M7-T5)

## Where we are
Milestone: M7 - WASM binary management   Task: M7-T5 - forward LSP settings   Status: done and committed
M0-M6 gates are closed and tagged locally (`m0-done`…`m6-done`). M7-T0/T1/T2/T3/T4 committed; next task after this commit is M7-T6 (release workflow).

## What I just did (facts only)
- Added `src/settings.rs` (D-070): reads `lsp.restclient-lsp.settings` and normalizes it into `{ "restclient": ... }`, unwrapping arrays/nested shapes and defaulting to an empty section.
- Implemented both `language_server_initialization_options` and `language_server_workspace_configuration` hooks in `src/lib.rs`; command args/env stay empty and nothing is logged.
- Verified from Zed's `lsp_store.rs` that the extension's workspace-configuration object is indexed by the requested section (`restclient`); the native server requests exactly that section.
- Workspace check, fmt `--check`, clippy `-D warnings` and tests (317 passed, 0 failed) are green. TASKS/DECISIONS/STATE/HANDOFF updated.

## Half-finished / uncommitted
- None, tree clean.

## Next 3 steps (concrete, in order)
1. Commit M7-T5 as one atomic commit (`feat(ext): forward LSP settings [M7-T5]`).
2. M7-T6: add `.github/workflows/release.yml` mirroring the eight D-067 triples, SHA-pinned actions, building `restclient-lsp` + `restclient`, packaging exact `restclient-lsp-<version>-<triple>.{tar.gz|zip}` names, generating `SHA256SUMS`, and uploading to the release; validate YAML locally.
3. M7-T7: document automatic install/verification, `binary.path` override and known limitations (OQ-006 repository placeholder, musl/PATH/offline) in README/SETTINGS/ARCHITECTURE/CHANGELOG.

## Gotchas learned this session
- Zed indexes the workspace-configuration object returned by an extension with `.get(section)`; returning bare settings would make the native server see `Null`.
- Workspace edition is 2021: `let ... && ...` chains are not allowed (Zed's own newer sources use them); use nested `if`.
- Workspace clippy denies `manual_let_else` and `single_match_else`; use `let Ok(x) = ... else { ... }`.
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
cargo check: pass  clippy: pass  fmt: pass  tests: workspace suite green (317 passed, 0 failed; 41 LSP unit + 43 LSP integration/protocol + 26 extension tests)  wasm build: fail locally (target missing)  deny: pass (root + fuzz, last run M7-T1)  audit: pass (306 locked crates, no vulnerabilities, last run M7-T1)  fuzz smoke: CI only
