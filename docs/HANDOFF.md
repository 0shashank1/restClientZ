# HANDOFF
Updated: 2026-11-28T11:10:00Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: current HEAD (M7-GATE)

## Where we are
Milestone: M8 - Completion/hover/navigation/code actions   Task: M8-TN - expand M8 from prompt.md §11   Status: not started
M0-M7 gates are closed and tagged locally (`m0-done`…`m7-done`); no push. Next task is M8-TN (expand M8 into tasks).

## What I just did (facts only)
- Clean clone of HEAD `c4d46b5` with `CARGO_TARGET_DIR` under `/home` passed: check, fmt `--check`, clippy `-D warnings`, tests (318 passed, 0 failed), docs, doc-tests, root + fuzz `deny check`, YAML parse and 4 Python packaging tests.
- `cargo audit` scanned 306 locked crates against 1571 advisories with exit 0 on retry; the first attempt logged transient crates.io yanked-check timeouts. Logs: `target/agent-logs/m7-gate.log` and `m7-gate-audit-retry.log` in the working repo.
- TASKS M7-GATE ticked with evidence; STATE/HANDOFF/CHANGELOG refreshed. No source changes in this gate commit.

## Half-finished / uncommitted
- None, tree clean.

## Next 3 steps (concrete, in order)
1. M8-TN: expand M8 from `prompt.md` §11 into tasks in `docs/TASKS.md` and commit that expansion (`docs(tasks): expand M8`) before starting any M8 work.
2. Read the first unchecked M8 task and follow AGENTS.md §2.2 (plan → tests → code → verify → record → commit).
3. If a Zed binary, `wasm32-wasip2` target, nightly/cargo-fuzz or network CI is available, close the unverified items listed below.

## Gotchas learned this session
- Zed's `download_file` extracts `GzipTar`/`Zip` immediately, so checksum verification needs an uncompressed copy first (two requests; D-069).
- Zed indexes the workspace-configuration object by the requested section, hence the `{ "restclient": ... }` wrapper (D-070).
- Workspace edition is 2021: no `let ... && ...` chains; clippy denies `manual_let_else` and `single_match_else`.
- `/tmp` is a 7.7G tmpfs: use `CARGO_TARGET_DIR` under `/home` for clean-clone runs (`/usr/bin/ld.bfd: final link failed: No space left on device` otherwise).
- `cargo audit` can transiently fail yanked checks with `registry: request could not be completed in the allotted timeframe`; a retry succeeded with exit 0.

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
cargo check: pass  clippy: pass  fmt: pass  tests: workspace suite green (318 passed, 0 failed; 41 LSP unit + 43 LSP integration/protocol + 27 extension tests)  docs/doc-tests: pass  Python packaging tests: 4 passed  YAML parse: pass  wasm build: fail locally (target missing)  deny: pass (root + fuzz, clean clone)  audit: pass (306 locked crates, no vulnerabilities, retry)  fuzz smoke: CI only
