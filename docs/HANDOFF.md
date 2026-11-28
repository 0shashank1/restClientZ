# HANDOFF
Updated: 2026-11-28T10:50:00Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: current HEAD (M7-T7)

## Where we are
Milestone: M7 - WASM binary management   Task: M7-GATE - clean-clone verification and local tag   Status: in progress
M0-M6 gates are closed and tagged locally (`m0-done`…`m6-done`). M7-T0 through T7 are committed.

## What I just did (facts only)
- README §1 now documents the four-step resolution (setting → PATH → verified cache → checksummed release download), pre-extraction SHA-256 verification, the cache marker and first-run network access; stale M0 status/limitation text was corrected.
- README known limitations cover 32-bit x86/unsupported targets, glibc-only Linux auto-install, offline/PATH fallback and the OQ-006 placeholder repository. README repository layout now lists `scripts/`.
- `docs/SETTINGS.md` records the M7 `binary.path` resolution order and settings forwarding under the `restclient` section; `docs/ARCHITECTURE.md` records the M7 extension modules and release workflow; `CHANGELOG.md` has M7 Added/Verified entries.
- Workspace check, fmt `--check`, clippy `-D warnings` and tests (318 passed, 0 failed) are green. TASKS/STATE/HANDOFF updated.

## Half-finished / uncommitted
- M7-GATE state-file updates are in the working tree; tree compiles and local checks pass.

## Next 3 steps (concrete, in order)
1. Run the clean-clone suite from a fresh clone of HEAD with `CARGO_TARGET_DIR` under `/home`: check, fmt, clippy, tests, docs, doc-tests, root + fuzz `deny check` and `audit`.
2. Record the results in TASKS/STATE/HANDOFF, confirm docs match the code, commit the gate and create the local `m7-done` tag (no push).
3. M8-TN: expand M8 from `prompt.md` §11 into tasks in `docs/TASKS.md` and commit that expansion (`docs(tasks): expand M8`) before starting any M8 work.

## Gotchas learned this session
- Zed's `download_file` extracts `GzipTar`/`Zip` immediately, so checksum verification needs an uncompressed copy first (two requests; D-069).
- Zed indexes the workspace-configuration object by the requested section, hence the `{ "restclient": ... }` wrapper (D-070).
- Workspace edition is 2021: `let ... && ...` chains are not allowed; workspace clippy also denies `manual_let_else` and `single_match_else`.
- `/tmp` is a 7.7G tmpfs: use `CARGO_TARGET_DIR` under `/home` for clean-clone gate runs (`/usr/bin/ld.bfd: final link failed: No space left on device` otherwise).
- Python tests create `scripts/__pycache__`; `.gitignore` now ignores `__pycache__/` and `*.pyc`.

## Unverified / assumptions
- WASM build (`wasm32-wasip2` target missing), including `std::fs` and `sha2` under WASI; Zed dev-extension install/UI; GitHub Actions execution; `cross` cross-compilation; real release download/checksum flow.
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
