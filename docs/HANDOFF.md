# HANDOFF
Updated: 2026-11-27T21:29:00Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: current HEAD (M4-GATE; tagged `m4-done`)

## Where we are
Milestone: M4 - HTTP executor + CLI send   Task: M4-GATE   Status: done
M0-M3 gates are closed with local tags; M4-T0…T9 and M4-GATE are ticked. Next step is M5-TN: expand M5 from `prompt.md` §11 in a `docs(tasks)` commit before starting M5.

## What I just did (facts only)
- Closed M4-GATE: all M4 tasks ticked, evidence recorded next to the gate in `docs/TASKS.md`.
- Verified the clean clone at `60d946f` (first attempt failed only because `/tmp` ran out of space linking a duplicate target; rerun with the shared on-disk target passed).
- Clean-clone results: check, fmt, clippy `-D warnings`, workspace tests (0 failed), doc-tests, docs, root + fuzz `deny check` and `cargo audit` (281 locked crates, no vulnerabilities).
- Recorded redaction evidence from HTTP formatter/cURL snapshots and CLI e2e assertions; response files mask sensitive headers and cURL output masks URL/header/body secrets.
- Updated `docs/STATE.md`, `docs/HANDOFF.md`, `docs/TASKS.md`, `docs/ARCHITECTURE.md`, `CHANGELOG.md` and added a `Verified in M4` section; prepared local `m4-done` tag after the gate commit.

## Half-finished / uncommitted
- None; the tree is clean. The gate-docs commit is at HEAD and tagged `m4-done`; the last code/test commit was `60d946f`.

## Next 3 steps (concrete, in order)
1. Commit the gate docs with `chore(m4): close milestone gate [M4-GATE]` and tag `m4-done` locally.
2. Expand M5 tasks from `prompt.md` §11 in a `docs(tasks)` commit before starting M5.
3. Start M5-T1 from the expanded checklist; run the baseline suite from AGENTS.md §5 first.

## Gotchas learned this session
- A clean clone with its own `target/` can exhaust `/tmp` tmpfs (2.4 GB target vs 1.7 GB free); use `CARGO_TARGET_DIR` on the `/home` filesystem when verifying clean source.
- `cargo audit` reports no failure output beyond scanning; the command exit status is the reliable signal.
- `--line` is 1-based to accept Zed's `$ZED_ROW` unchanged; `check` exits 3 on diagnostics and `--fail-on-http-error` exits 4.
- `set_body_string` in wiremock forces `content-type: text/plain`; use `set_body_bytes` for JSON-response assertions.

## Unverified / assumptions
- `allowExternalFiles` is documented but not wired; the preparer rejects all workspace escapes.
- Proxy/TLS behaviour was exercised only by local wiremock tests; no real proxy or remote TLS endpoint locally.
- 60-second nightly fuzz smoke, WASM build, Zed UI and GitHub Actions execution remain CI-only locally.

## Open questions for the human
- OQ-006: real repository URL (placeholder remains before publishing).
- OQ-007: optional dedicated security contact for `docs/SECURITY.md`.

## State of the build
cargo check: pass  clippy: pass  fmt: pass  tests: workspace suite green (19 CLI unit + 6 CLI e2e + 54 core unit + 4 core proptest + 35 http unit + 11 transport integration + 5 format integration + 3 curl integration + 64 syntax + 3 snapshot + 2 syntax proptest + 1 boundary)  wasm build: fail locally (target missing)  deny: pass (root + fuzz)  audit: pass (281 locked crates)  fuzz smoke: CI only
