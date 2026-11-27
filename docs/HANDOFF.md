# HANDOFF
Updated: 2026-11-27T21:27:14Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: current HEAD (M4-T9)

## Where we are
Milestone: M4 - HTTP executor + CLI send   Task: M4-T9 - CLI end-to-end tests   Status: done
M0-M3 gates are closed with local tags; M4 tasks T0-T9 are ticked. Next step is M4-GATE.

## What I just did (facts only)
- Added `crates/restclient-cli/tests/cli_e2e.rs` with 6 tests that spawn the compiled `restclient` binary against wiremock and use temporary workspaces with settings files.
- Covered `send --line`, `--name`, `--all`, `--format pretty|raw|json`, `--env`, stdout output, `--output` file and `--output` directory with zero-padded `.httpresp` names.
- Covered the tasks.json-style argv (`send /absolute/file.http --line 6`), `check` exit 3 with diagnostics, `--fail-on-http-error` exit 4, and redacted cURL output.
- Added `wiremock = "=0.6.5"` as a CLI dev dependency (already pinned for the HTTP crate; no new version in the lockfile).
- Updated TASKS/STATE/ARCHITECTURE/CHANGELOG; full local verification is green.

## Half-finished / uncommitted
- None after the M4-T9 commit; the tree is clean.

## Next 3 steps (concrete, in order)
1. M4-GATE: run the full suite from a clean clone (check, fmt, clippy, tests, docs, doc-tests, root + fuzz deny, audit), record evidence in TASKS.md, refresh CHANGELOG/ARCHITECTURE/HANDOFF and tag `m4-done`.
2. Expand M5 tasks from `prompt.md` §11 in a `docs(tasks)` commit before starting M5.
3. Start M5-T1 from the expanded checklist.

## Gotchas learned this session
- wiremock's `set_body_string` injects `content-type: text/plain`; use `set_body_bytes` when testing JSON parsing of responses.
- Raw output returns body bytes verbatim (no added newline); integration assertions must match the exact server body.
- Spawn the CLI via `tokio::task::spawn_blocking` inside `#[tokio::test]` so blocking process I/O never runs on the async runtime.
- `CARGO_BIN_EXE_restclient` is provided by Cargo for integration tests in the CLI package.

## Unverified / assumptions
- `allowExternalFiles` is documented but not wired; the preparer rejects all workspace escapes.
- Proxy/TLS behaviour was exercised only by local wiremock tests; no real proxy or remote TLS endpoint locally.
- 60-second nightly fuzz smoke, WASM build, Zed UI and GitHub Actions execution remain CI-only locally.

## Open questions for the human
- OQ-006: real repository URL (placeholder remains before publishing).
- OQ-007: optional dedicated security contact for `docs/SECURITY.md`.

## State of the build
cargo check: pass  clippy: pass  fmt: pass  tests: workspace suite green (19 CLI unit + 6 CLI e2e + 54 core unit + 4 core proptest + 35 http unit + 11 transport integration + 5 format integration + 3 curl integration + 64 syntax + 3 snapshot + 2 syntax proptest + 1 boundary)  wasm build: fail locally (target missing)  deny: pass (root + fuzz)  audit: pass (271 locked crates)  fuzz smoke: CI only
