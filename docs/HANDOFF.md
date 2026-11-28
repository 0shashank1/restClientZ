# HANDOFF
Updated: 2026-11-28T13:35:00Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: M9-T1 commit

## Where we are
Milestone: M9 - P1 features   Task: M9-T2 - cURL import   Status: not started
M0-M8 gates are closed and tagged locally (`m0-done`…`m8-done`); M9-T0 is committed. Nothing has been pushed.

## What I just did (facts only)
- M9-T1 validates `X-Request-Type: GraphQL` bodies in `crates/restclient-http/src/prepare.rs` against the documented JSON `query`/`variables` envelope, with four fixed typed `PrepareError` variants and stable LSP error codes.
- `Content-Type: application/json` is added only when the request does not already set one; the `X-Request-Type` header is retained.
- Unit tests cover valid, explicit-content-type, malformed-JSON, non-object, missing-query and bad-variables bodies; `reqwest_transport.rs` proves the exact body is sent to a local wiremock server.
- SYNTAX documents the validation rules, CHANGELOG records M9-T1, and D-081 records the JSON-envelope decision.
- Workspace check, fmt `--check`, clippy `-D warnings`, 369 tests, docs and doc-tests are green. Logs: `target/agent-logs/m9-t1-*`.

## Half-finished / uncommitted
- The M9-T1 tree is being committed as one task; no implementation work is in progress.

## Next 3 steps (concrete, in order)
1. Add a pure cURL parser (method, URL, headers, cookies, raw/form bodies, basic user/password) that renders canonical `.http` text without secret-bearing diagnostics.
2. Add a `Convert cURL to request` code action with UTF-16-safe selected-range edits and value-free titles/arguments; add parser tests and a golden transcript.
3. Update docs/CHANGELOG, run full verification and commit as M9-T2.

## Gotchas learned this session
- GraphQL is detected from the resolved `PreparedRequest` header, not the raw `Template`; header values may contain variables.
- Body text from a trailing blank line includes a final newline; the wiremock fixture omits it so exact-body matching is meaningful.
- Serde JSON parse errors are used only as fixed diagnostics and never echo request bodies.
- D-081 keeps `tests/fixtures/http/queries.http` raw-query text for parser snapshots only; SYNTAX remains authoritative for execution.

## Unverified / assumptions
- WASM build (`wasm32-wasip2` target missing), Zed dev-extension install/UI, GitHub Actions execution, `cross` and a real release download remain CI-only.
- Nightly fuzz smoke (no nightly/cargo-fuzz/C++ compiler locally); real proxy/TLS endpoints.
- OQ-006: automatic install still uses the placeholder repository `example/restclientzed`; PATH/`binary.path` overrides work.
- OQ-007: optional dedicated security contact for `docs/SECURITY.md`.

## Open questions for the human
- OQ-006: real repository URL placeholder blocks automatic LSP download.
- OQ-007: optional dedicated security contact for `docs/SECURITY.md`.

## State of the build
cargo check: pass  clippy: pass  fmt: pass  tests: 369 passed, 0 failed  docs/doc-tests: pass  wasm build: not run locally  deny/audit: last green at M8-GATE (no dependency changes since)  fuzz smoke: CI only
