# HANDOFF
Updated: 2026-11-28T09:12:00Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: current HEAD (M7-T2)

## Where we are
Milestone: M7 - WASM binary management   Task: M7-T2 - platform → asset naming contract   Status: done and committed
M0-M6 gates are closed and tagged locally (`m0-done`…`m6-done`). M7-T0/T1 committed; next task after this commit is M7-T3 (resolution order).

## What I just did (facts only)
- Added `src/platform.rs` (D-067): pure `asset_target(os, arch)` mapping six supported `(Os, Architecture)` pairs to release triples, archive extension and `DownloadedFileType`; `asset_name(version, target)` renders `restclient-lsp-<version>-<triple>.<ext>`; `RELEASE_TRIPLES` lists all eight published targets and `CHECKSUMS_ASSET` is fixed.
- Linux selects `gnu` (Zed reports no libc flavour); musl archives remain published for manual installs and will be documented as a known limitation in M7-T7. 32-bit `X86` returns `None`.
- Added three unit tests; workspace check, fmt `--check`, clippy `-D warnings` and tests (295 passed, 0 failed) are green. Module is `#[cfg(test)]`-gated until M7-T3/T4 call it. TASKS/DECISIONS/STATE/HANDOFF updated.

## Half-finished / uncommitted
- None, tree clean.

## Next 3 steps (concrete, in order)
1. Commit M7-T2 as one atomic commit (`feat(ext): map Zed platforms to release assets [M7-T2]`).
2. M7-T3: implement `language_server_command` resolution order (settings `binary.path` → `worktree.which("restclient-lsp")` → cached verified install) using verified signatures; keep selection helpers pure and unit-tested.
3. M7-T4: download `SHA256SUMS` + selected asset, verify SHA-256 before extraction, set executable bit, delete old versions, report installation status; unit-test parsing/mismatch cases with canned fixtures.

## Gotchas learned this session
- Workspace clippy denies `expect_used` even in unit tests unless the test module has `#![allow(clippy::expect_used)]` (as in `src/platform.rs`).
- A helper used only by tests triggers workspace `dead_code = deny`; keep new pure helpers `#[cfg(test)]`-gated until production code calls them.
- Zed's `current_platform()` returns only `(Os, Architecture)`; there is no libc flavour, so musl cannot be auto-selected.
- `/tmp` is a 7.7G tmpfs: use `CARGO_TARGET_DIR` under `/home` for clean-clone gate runs.
- `zed_extension_api` signatures are authoritative in docs.rs + `wit/since_v0.0.6/*.wit`, not only `src/`.

## Unverified / assumptions
- WASM build (`wasm32-wasip2` target missing), including `sha2` and the new platform helpers under WASI; Zed dev-extension install/UI behaviour; GitHub Actions execution.
- Nightly fuzz smoke (no nightly/cargo-fuzz/C++ compiler locally); real proxy/TLS endpoints; Zed task execution for `terminal`.
- `NativeSystemProvider::local_offset_seconds` returns 0 (UTC), so `$localDatetime` follows UTC until a timezone source is pinned.
- Diagnostics still use an empty environment set; execution uses settings-backed environments and dotenv.
- Reopening a cached response writes a new `.httpresp` file rather than reusing the original path (D-062).
- `window/workDoneProgress/cancel` notifications are unhandled; cancellation is via the `restclient.cancel {id}` lens/command (D-064).
- Repository URL remains a placeholder (OQ-006); the release workflow must not hard-code a guessed owner/repo.

## Open questions for the human
- OQ-006: real repository URL placeholder remains in manifests/CHANGELOG links.
- OQ-007: optional dedicated security contact for `docs/SECURITY.md`.

## State of the build
cargo check: pass  clippy: pass  fmt: pass  tests: workspace suite green (295 passed, 0 failed; 41 LSP unit + 43 LSP integration/protocol + 4 extension tests)  wasm build: fail locally (target missing)  deny: pass (root + fuzz)  audit: pass (306 locked crates, no vulnerabilities)  fuzz smoke: CI only
