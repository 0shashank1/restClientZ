# HANDOFF
Updated: 2026-11-28T09:25:00Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: current HEAD (M7-T3)

## Where we are
Milestone: M7 - WASM binary management   Task: M7-T3 - language server resolution order   Status: done and committed
M0-M6 gates are closed and tagged locally (`m0-done`…`m6-done`). M7-T0/T1/T2 committed; next task after this commit is M7-T4 (download with checksum verification).

## What I just did (facts only)
- Added `src/resolve.rs` (D-068): pure setting → `$PATH` → verified-cache selection, cached executable/marker naming helpers and a fixed `Failed("restclient-lsp not found")` status string; 7 unit tests.
- Rewrote `language_server_command` in `src/lib.rs` to collect candidates, apply that order, check cached binary + `.sha256-verified` marker with `fs::metadata`, and emit value-free `None`/`Failed` installation statuses.
- Verified the approach against Zed's official extension sources (`zed-extensions/toml/src/toml.rs`, `zed-extensions/zig/src/zig.rs`) — settings path → `worktree.which` → cached path with `fs::metadata`.
- Workspace check, fmt `--check`, clippy `-D warnings` and tests (302 passed, 0 failed) are green. No new dependencies, no `unsafe`. TASKS/DECISIONS/STATE/HANDOFF updated.

## Half-finished / uncommitted
- None, tree clean.

## Next 3 steps (concrete, in order)
1. Commit M7-T3 as one atomic commit (`feat(ext): resolve language server binary [M7-T3]`).
2. M7-T4: use `latest_github_release`, `SHA256SUMS`, `sha256_hex`, the platform/asset mapping and the cached-path contract from T2/T3 to download and verify before extraction; write the `.sha256-verified` marker, set executable bit, delete superseded versions, and unit-test parsing/mismatch cases with canned fixtures.
3. M7-T5: forward `lsp.restclient-lsp.settings` through the initialization-options/workspace-configuration hooks using the verified signatures (D-066).

## Gotchas learned this session
- Zed extensions can use `std::fs` inside their working directory; `download_file` paths are relative to it (confirmed from official Zed extension sources).
- Workspace `dead_code = deny`: `version_dir_name` is `#[cfg(test)]` until M7-T4 uses it in production.
- Workspace clippy denies `expect_used` even in unit tests unless the test module has `#![allow(clippy::expect_used)]`.
- `/tmp` is a 7.7G tmpfs: use `CARGO_TARGET_DIR` under `/home` for clean-clone gate runs.
- `zed_extension_api 0.7.0` exposes no extension-directory accessor; cached-install discovery must use relative paths and `fs::read_dir(".")`.

## Unverified / assumptions
- WASM build (`wasm32-wasip2` target missing), including `std::fs` and the new helpers under WASI; Zed dev-extension install/UI behaviour; GitHub Actions execution.
- Nightly fuzz smoke (no nightly/cargo-fuzz/C++ compiler locally); real proxy/TLS endpoints; Zed task execution for `terminal`.
- Cached-install marker is not yet written (M7-T4), so the third resolution branch is untestable end-to-end until then.
- `NativeSystemProvider::local_offset_seconds` returns 0 (UTC), so `$localDatetime` follows UTC until a timezone source is pinned.
- Diagnostics still use an empty environment set; execution uses settings-backed environments and dotenv.
- Reopening a cached response writes a new `.httpresp` file rather than reusing the original path (D-062).
- `window/workDoneProgress/cancel` notifications are unhandled; cancellation is via the `restclient.cancel {id}` lens/command (D-064).
- Repository URL remains a placeholder (OQ-006); the release workflow must not hard-code a guessed owner/repo.

## Open questions for the human
- OQ-006: real repository URL placeholder remains in manifests/CHANGELOG links.
- OQ-007: optional dedicated security contact for `docs/SECURITY.md`.

## State of the build
cargo check: pass  clippy: pass  fmt: pass  tests: workspace suite green (302 passed, 0 failed; 41 LSP unit + 43 LSP integration/protocol + 11 extension tests)  wasm build: fail locally (target missing)  deny: pass (root + fuzz, last run M7-T1)  audit: pass (306 locked crates, no vulnerabilities, last run M7-T1)  fuzz smoke: CI only
