# HANDOFF
Updated: 2026-11-28T10:25:00Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: current HEAD (M7-T6)

## Where we are
Milestone: M7 - WASM binary management   Task: M7-T6 - release workflow and asset contract   Status: done and committed
M0-M6 gates are closed and tagged locally (`m0-done`…`m6-done`). M7-T0 through T6 are committed; next task is M7-T7 (user documentation).

## What I just did (facts only)
- Added `.github/workflows/release.yml` (D-071): create-release → 8-target build matrix → checksums job, using only the SHA-pinned checkout/toolchain/cache actions from `ci.yml` plus preinstalled `gh` (no guessed owner/repo, no new action SHA).
- Added `scripts/package_release.py` and `scripts/test_package_release.py`: exact asset naming, tar/zip layout, GNU-format `SHA256SUMS`; 4 Python tests pass locally.
- Added a Rust test in `src/platform.rs` that reads the workflow and asserts all eight triples and the name template are mirrored.
- Validated workflow with PyYAML; workspace check, fmt `--check`, clippy `-D warnings` and tests (318 passed, 0 failed) are green. TASKS/DECISIONS/STATE/HANDOFF updated.

## Half-finished / uncommitted
- None, tree clean.

## Next 3 steps (concrete, in order)
1. Commit M7-T6 as one atomic commit (`ci: add checksummed release workflow [M7-T6]`).
2. M7-T7: update README install section (automatic download/verification, `binary.path` override, known limitations incl. OQ-006 and musl), SETTINGS.md, ARCHITECTURE.md and CHANGELOG.md.
3. M7-GATE: confirm all tasks ticked, run clean-clone full suite (root + fuzz deny, audit, docs), refresh CHANGELOG/ARCHITECTURE/HANDOFF, create local `m7-done` tag.

## Gotchas learned this session
- GitHub Actions must be pinned by SHA; reusing the three SHAs already verified in `ci.yml` avoids inventing new ones. `gh` is preinstalled, so no release-action SHA is needed.
- `cross 0.2.5` (crates.io, MIT OR Apache-2.0, last published 2023-02-04) is a CI-only build tool for Linux cross targets, not a workspace dependency.
- Current GitHub runner labels for Intel macOS are `macos-15-intel`/`macos-26-intel`, not `macos-13` (verified in GitHub docs).
- Python's standard library (`tarfile`, `zipfile`, `hashlib`) is enough for cross-runner packaging; no new runtime dependency.
- `/tmp` is a 7.7G tmpfs: use `CARGO_TARGET_DIR` under `/home` for clean-clone gate runs.

## Unverified / assumptions
- WASM build (`wasm32-wasip2` target missing), GitHub Actions execution and `cross` cross-compilation; real release upload/download and Zed dev-extension install/UI.
- Nightly fuzz smoke (no nightly/cargo-fuzz/C++ compiler locally); real proxy/TLS endpoints.
- OQ-006: automatic install uses the placeholder repository `example/restclientzed` and cannot succeed until the real URL/repo is supplied; PATH/binary.path overrides work.
- `NativeSystemProvider::local_offset_seconds` returns 0 (UTC), so `$localDatetime` follows UTC until a timezone source is pinned.
- Diagnostics still use an empty environment set; execution uses settings-backed environments and dotenv.
- Reopening a cached response writes a new `.httpresp` file rather than reusing the original path (D-062).
- `window/workDoneProgress/cancel` notifications are unhandled; cancellation is via the `restclient.cancel {id}` lens/command (D-064).

## Open questions for the human
- OQ-006: real repository URL placeholder remains in manifests/CHANGELOG links and now blocks automatic LSP download.
- OQ-007: optional dedicated security contact for `docs/SECURITY.md`.

## State of the build
cargo check: pass  clippy: pass  fmt: pass  tests: workspace suite green (318 passed, 0 failed; 41 LSP unit + 43 LSP integration/protocol + 27 extension tests)  Python packaging tests: 4 passed  YAML parse: pass  wasm build: fail locally (target missing)  deny: pass (root + fuzz, last run M7-T1)  audit: pass (306 locked crates, no vulnerabilities, last run M7-T1)  fuzz smoke: CI only
