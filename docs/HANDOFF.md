# HANDOFF
Updated: 2026-11-28T18:50:00Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: M9-T3 tree

## Where we are
Milestone: M9 - P1 features   Task: M9-T4 - Digest authentication   Status: not started
M0-M8 gates are closed and tagged locally (`m0-done`…`m8-done`); M9-T0/T1/T2 are committed. Nothing has been pushed.

## What I just did (facts only)
- M9-T3 adds `restclient-lsp::history::HistoryStore`, an atomic bounded JSONL store under `responseDir/history` gated by `historyEnabled`.
- Default entries persist request name/method/scheme+host, status, size, timing and redacted request/response headers; no response body is stored.
- `allowUnredactedHistory` is a new default-off setting that enables raw bodies (capped/truncated), full URLs and raw headers.
- Sends record history from the existing off-loop task via `spawn_blocking`; `restclient.clearHistory` now deletes the persistent file as well as in-memory records.
- Response `.httpresp` files and history use Unix `0600`/`0700` permissions. Unit tests and two golden transcripts cover redaction, bounding, permissions and clearing.
- SETTINGS, SECURITY, README, QA, ARCHITECTURE, CHANGELOG and D-083 document the behaviour. Workspace check, fmt `--check`, clippy `-D warnings`, 384 tests, docs and doc-tests are green. Logs: `target/agent-logs/m9-t3-*`.

## Half-finished / uncommitted
- The M9-T3 tree is being committed as one task; no implementation work is in progress.

## Next 3 steps (concrete, in order)
1. Inspect `PreparedRequest`, `SendOptions`, `ReqwestTransport::send`, `prepare::basic_auth` and `SendErrorKind` for the digest credential/challenge seam.
2. Add a pure RFC digest module plus a pinned `md-5` dependency, verify its licence/MSRV, and record the choice in DECISIONS before wiring a single retry in the native transport.
3. Add pure unit vectors and a wiremock challenge-response test, run dependency checks and full verification, then commit M9-T4.

## Gotchas learned this session
- History writes must be atomic: opening with truncate before writing made golden tests observe partial JSON. Writes now go through a unique temp file plus rename.
- `std::env::temp_dir()` based tests need unique directory names; repeated sends to one id can hit `AlreadyRunning`, so wait for the execution record between sends.
- `RecordedBody` tests must use distinct markers when asserting FIFO eviction; identical bodies cannot prove which entry survived.
- Clippy in this workspace denies `cast_possible_truncation`; clamp with `u64::try_from` rather than casting milliseconds.
- The rust toolchain’s fmt/clippy binaries live in `/tmp/opencode/rust-tools/usr/bin`; export that PATH before cargo fmt/clippy.

## Unverified / assumptions
- WASM build (`wasm32-wasip2` target missing), Zed dev-extension install/UI, GitHub Actions execution, `cross` and a real release download remain CI-only.
- Nightly fuzz smoke (no nightly/cargo-fuzz/C++ compiler locally); real proxy/TLS endpoints.
- OQ-006: automatic install still uses the placeholder repository `example/restclientzed`; PATH/`binary.path` overrides work.
- OQ-007: optional dedicated security contact for `docs/SECURITY.md`.

## Open questions for the human
- OQ-006: real repository URL placeholder blocks automatic LSP download.
- OQ-007: optional dedicated security contact for `docs/SECURITY.md`.

## State of the build
cargo check: pass  clippy: pass  fmt: pass  tests: 384 passed, 0 failed  docs/doc-tests: pass  wasm build: not run locally  deny/audit: last green at M8-GATE (no dependency changes since)  fuzz smoke: CI only
