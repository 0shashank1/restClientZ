# HANDOFF
Updated: 2026-11-28T13:05:00Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: M9-T0 commit

## Where we are
Milestone: M9 - P1 features   Task: M9-T1 - GraphQL request preparation   Status: not started
M0-M8 gates are closed and tagged locally (`m0-done`…`m8-done`); M9-TN expansion is committed. Nothing has been pushed.

## What I just did (facts only)
- M9-TN expansion committed at `055495c` with D-079; M9 is split into T0 prompts, T1 GraphQL, T2 cURL import, T3 history, T4 digest, T5 AWS SigV4, T6 TLS certs/CA, T7 host confirmation, T8 combined corpus/docs, then GATE.
- M9-T0 wires prompt values: CLI `send --prompt NAME=VALUE` (secret, repeatable), `--public-prompt NAME=VALUE`, piped `NAME=VALUE` stdin; LSP `prompts`, `publicPrompts` and `RESTCLIENT_PROMPT_<NAME>`.
- `ResolvedValue` and CLI/LSP settings/args debug output now mask secrets; unresolved prompts still obey `unresolvedVariables` (`block` by default).
- README, SETTINGS, SYNTAX and CHANGELOG document the exact fallbacks and D-080; D-010 remains the Zed free-text limitation.
- Workspace check, fmt `--check`, clippy `-D warnings`, 366 tests, docs and doc-tests are green. Logs: `target/agent-logs/m9-t0-*`.

## Half-finished / uncommitted
- The M9-T0 tree is being committed as one task; no implementation work is in progress.

## Next 3 steps (concrete, in order)
1. Add typed `PrepareError` variants and GraphQL JSON-body validation in `crates/restclient-http/src/prepare.rs` for `X-Request-Type: GraphQL`.
2. Set `Content-Type: application/json` when absent and add a local-server integration test plus SYNTAX/SETTINGS updates.
3. Run fmt/check/clippy/tests/docs and commit as M9-T1.

## Gotchas learned this session
- CLI stdin must only be read when `!stdin().is_terminal()`; `Command::output()` supplies null stdin, so tests can use a separate piped helper.
- `ResolvedValue` previously derived `Debug` and printed secret text; manual masked `Debug` is now required.
- Clippy denies `assert!(x.is_empty())`; use `assert_eq!` for empty collections.
- Prompt values are global resolver inputs by name; prompt-first precedence is intentional in core.
- `restclient curl` has no prompt flags and intentionally uses settings/environments only.

## Unverified / assumptions
- WASM build (`wasm32-wasip2` target missing), Zed dev-extension install/UI, GitHub Actions execution, `cross` and a real release download remain CI-only.
- Nightly fuzz smoke (no nightly/cargo-fuzz/C++ compiler locally); real proxy/TLS endpoints.
- OQ-006: automatic install still uses the placeholder repository `example/restclientzed`; PATH/`binary.path` overrides work.
- OQ-007: optional dedicated security contact for `docs/SECURITY.md`.

## Open questions for the human
- OQ-006: real repository URL placeholder blocks automatic LSP download.
- OQ-007: optional dedicated security contact for `docs/SECURITY.md`.

## State of the build
cargo check: pass  clippy: pass  fmt: pass  tests: 366 passed, 0 failed  docs/doc-tests: pass  wasm build: not run locally  deny/audit: last green at M8-GATE (no dependency changes since)  fuzz smoke: CI only
