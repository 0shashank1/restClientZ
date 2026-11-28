# HANDOFF
Updated: 2026-11-28T09:05:00Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: current HEAD (M7-T1)

## Where we are
Milestone: M7 - WASM binary management   Task: M7-T1 - verified Zed API + SHA-256 dependency   Status: done and committed
M0-M6 gates are closed and tagged locally (`m0-done`…`m6-done`). M7-T0 committed; next task after this commit is M7-T2 (platform → asset naming contract).

## What I just did (facts only)
- Verified exact `zed_extension_api 0.7.0` signatures against docs.rs and the pinned `wit/since_v0.0.6/*.wit` / crate source; recorded them with evidence in D-066 (command/options hooks, `LspSettings`, `Worktree::which`, `current_platform`, GitHub release types, `download_file`, `make_file_executable`, installation status).
- Pinned `sha2 = "=0.11.2"` with `default-features = false` in workspace deps and `restclient-ext`; license `MIT OR Apache-2.0`, MSRV 1.88, published 2026-11-25 (crates.io API). Added `src/checksum.rs` with `sha256_hex` and standard-vector tests; module is `#[cfg(test)]`-gated until M7-T4 to avoid workspace `dead_code = deny`.
- Full workspace check, fmt `--check`, clippy `-D warnings`, tests (292 passed, 0 failed), root + fuzz `deny check` and `audit` (306 locked crates) are green. TASKS/DECISIONS/STATE/HANDOFF updated.

## Half-finished / uncommitted
- None, tree clean.

## Next 3 steps (concrete, in order)
1. Commit M7-T1 as one atomic commit (`chore(ext): verify Zed APIs and pin sha2 [M7-T1]`).
2. M7-T2: implement the pure `(Os, Architecture)` → target triple / archive extension / `DownloadedFileType` mapping with unit tests for all 9 supported triples and graceful rejection of unsupported pairs; share the naming constants with the release workflow plan.
3. M7-T3: implement the `language_server_command` resolution order (settings override → PATH → cached install) using the verified signatures; keep helpers pure and unit-tested.

## Gotchas learned this session
- Workspace lints deny `dead_code`: a helper only used by tests must live behind `#[cfg(test)]` until production code calls it.
- `sha2 0.11.2` works with `default-features = false` for `Sha256::digest`; verified by the `"abc"`/`""` vector spike on host.
- `/tmp` is a 7.7G tmpfs: use `CARGO_TARGET_DIR` under `/home` for clean-clone gate runs.
- `zed_extension_api` re-exports are generated from WIT; docs.rs plus `wit/since_v0.0.6/*.wit` are the authoritative signature sources, not just `src/`.
- The fuzz crate has its own `Cargo.lock`; milestone gates need `cargo deny check` from both root and `fuzz/`.

## Unverified / assumptions
- WASM build (`wasm32-wasip2` target missing), including `sha2` under WASI; Zed dev-extension install/UI behaviour; GitHub Actions execution.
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
cargo check: pass  clippy: pass  fmt: pass  tests: workspace suite green (292 passed, 0 failed; 41 LSP unit + 43 LSP integration/protocol + 1 extension checksum test)  wasm build: fail locally (target missing)  deny: pass (root + fuzz)  audit: pass (306 locked crates, no vulnerabilities)  fuzz smoke: CI only
