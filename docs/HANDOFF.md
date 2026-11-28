# HANDOFF
Updated: 2026-11-28T14:10:00Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: M9-T2 tree

## Where we are
Milestone: M9 - P1 features   Task: M9-T3 - bounded persistent request history   Status: not started
M0-M8 gates are closed and tagged locally (`m0-done`…`m8-done`); M9-T0/T1 are committed. Nothing has been pushed.

## What I just did (facts only)
- M9-T2 adds `restclient_syntax::curl_to_http`, a pure tokenizer/parser for pasted cURL commands with quoted arguments, `$'...'` escapes, line continuations, headers, cookies, basic auth, raw/form bodies and fixed value-free errors.
- The LSP emits `Convert cURL to request` as a fixed-title workspace edit through `DocumentSnapshot::byte_range`; no new capability kind or dispatch command was added.
- Parser unit tests and a golden transcript assert canonical output, exact UTF-16 ranges after an emoji, and absence of setting secrets in responses.
- SYNTAX, README, ARCHITECTURE, CHANGELOG and D-082 document the supported arguments and limitations.
- Workspace check, fmt `--check`, clippy `-D warnings`, 379 tests, docs and doc-tests are green. Logs: `target/agent-logs/m9-t2-*`.

## Half-finished / uncommitted
- The M9-T2 tree is being committed as one task; no implementation work is in progress.

## Next 3 steps (concrete, in order)
1. Inspect `historyEnabled`, `ExecutionService`, `DocumentPresenter` and `format_httpresp` to design a bounded persistent history store with redacted summaries.
2. Add Unix restrictive permissions, a default-off unredacted opt-in, and history deletion through `restclient.clearHistory`; keep I/O out of core.
3. Add unit/integration tests, update docs, run full verification and commit as M9-T3.

## Gotchas learned this session
- Blank-line body parsing preserves a trailing newline in raw bodies; exact-body wiremock fixtures must omit the final source newline.
- Code-action titles and errors must stay value-free, but the replacement edit legitimately contains the user's selected cURL text.
- Using `kind: None` for the cURL action avoids changing capability assertions and keeps D-076's value-free contract.
- Clippy in this workspace denies `while_let_loop`, `if_not_else`, `assert_is_empty` and `expect_used`; test modules need explicit allows for panic-style assertions.

## Unverified / assumptions
- WASM build (`wasm32-wasip2` target missing), Zed dev-extension install/UI, GitHub Actions execution, `cross` and a real release download remain CI-only.
- Nightly fuzz smoke (no nightly/cargo-fuzz/C++ compiler locally); real proxy/TLS endpoints.
- OQ-006: automatic install still uses the placeholder repository `example/restclientzed`; PATH/`binary.path` overrides work.
- OQ-007: optional dedicated security contact for `docs/SECURITY.md`.

## Open questions for the human
- OQ-006: real repository URL placeholder blocks automatic LSP download.
- OQ-007: optional dedicated security contact for `docs/SECURITY.md`.

## State of the build
cargo check: pass  clippy: pass  fmt: pass  tests: 379 passed, 0 failed  docs/doc-tests: pass  wasm build: not run locally  deny/audit: last green at M8-GATE (no dependency changes since)  fuzz smoke: CI only
