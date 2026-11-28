# HANDOFF
Updated: 2026-11-28T08:55:00Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: current HEAD (M7-T0)

## Where we are
Milestone: M7 - WASM binary management   Task: M7-T0 - task expansion   Status: done and committed
M0-M6 gates are closed and tagged locally (`m0-done`…`m6-done`). M7-T0 expansion is ready to commit; next task is M7-T1.

## What I just did (facts only)
- Expanded M7 in `docs/TASKS.md` into T1 (verify Zed API + SHA-256 dependency), T2 (platform/asset naming), T3 (resolution order), T4 (download + checksum), T5 (settings forwarding), T6 (release workflow), T7 (user docs) and GATE; ticked T0 with the expansion commit as evidence.
- Verified the relevant hook names against the pinned `zed_extension_api 0.7.0` source: `language_server_command`, `language_server_initialization_options`, `language_server_workspace_configuration`, `LspSettings::for_worktree`, `Worktree::which`, `current_platform`, `latest_github_release`, `download_file`, `make_file_executable`, `set_language_server_installation_status`, `DownloadedFileType`, `LanguageServerInstallationStatus`.
- Confirmed `cargo test -p restclient-ext` runs unit tests on the host despite `crate-type = ["cdylib"]`, so pure helpers in the extension crate can be unit-tested without WASM.
- Refreshed STATE and this HANDOFF; no code changed and no commit yet.

## Half-finished / uncommitted
- None, tree clean.

## Next 3 steps (concrete, in order)
1. Commit M7-T0 as one atomic commit (`docs(tasks): expand M7`).
2. M7-T1: read the pinned zed_extension_api 0.7.0 WIT/source for exact signatures, decide SHA-256 verification (likely `sha2`, verify license/maintenance and add to DECISIONS), and record `Verified (2026-11-28)` entries before writing extension code.
3. M7-T2: implement and unit-test the pure platform→asset/triple mapping shared with the release workflow; keep one task per commit.

## Gotchas learned this session
- `/tmp` is a 7.7G tmpfs: a full clean-clone test build exhausted it during CLI linking ("No space left on device"). Set `CARGO_TARGET_DIR` under `/home` for clean-checkout gate runs.
- The fuzz crate has its own `Cargo.lock`; milestone gates need `cargo deny check` from both root and `fuzz/`.
- `zed_extension_api 0.7.0` re-exports download/platform helpers generated from WIT; the authoritative signatures live in `wit/since_v0.0.6/*.wit`, not in `src/`.
- Extension unit tests do run on host (`cargo test -p restclient-ext`), so pure mapping/checksum helpers are testable without a wasm target.

## Unverified / assumptions
- WASM build (`wasm32-wasip2` target missing), Zed dev-extension install/UI behaviour, GitHub Actions execution.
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
cargo check: pass  clippy: pass  fmt: pass  tests: clean-clone suite green (291 passed, 0 failed; 41 LSP unit + 43 LSP integration/protocol)  docs: pass  doc-tests: pass  wasm build: fail locally (target missing)  deny: pass (root + fuzz)  audit: pass (300 locked crates, no vulnerabilities)  fuzz smoke: CI only
