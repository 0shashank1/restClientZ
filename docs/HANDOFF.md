# HANDOFF
Updated: 2026-11-28T08:15:00Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: current HEAD (M6-T3)

## Where we are
Milestone: M6 - LSP execution   Task: M6-T3 - native transport/settings wiring   Status: done
M0-M5 gates are closed and tagged locally (`m0-done`…`m5-done`). M6-T0…T3 are done; next task is M6-T4 (code lens and command capabilities).

## What I just did (facts only)
- `Backend::new` now uses `ReqwestTransport`; `Backend::with_transport` injects a `SharedTransport` for tests (D-059).
- `Settings::send_options` maps all eight executor settings; new `runtime.rs` supplies `NativeSystemProvider`, loads `.zed/restclient.env.json` and `.env` beneath Zed settings, and builds resolvers with `resolver_for`.
- `ExecutionService::send` now takes a per-call `&RequestPreparer`; `Backend::preparer_for` rebuilds it from the current snapshot/settings/root so commands will not see stale values.
- `workspace/didChangeConfiguration` replaces inline settings off-loop and re-fetches only when `initialize` recorded `workspace.configuration` support via `SettingsStore::set_configuration_supported`.
- Full workspace check, fmt `--check`, clippy `-D warnings`, tests, `deny check` and `audit` are green (300 locked crates, no vulnerabilities).

## Half-finished / uncommitted
- No half-done feature work. M6-T4 and later M6 tasks are not started.

## Next 3 steps (concrete, in order)
1. M6-T4: add `codeLensProvider { resolveProvider: false }`, `executeCommandProvider` with the M6 ids, and one UTF-16-anchored lens per request for Send/Copy as cURL/Cancel/Open Last Response.
2. M6-T5: dispatch `workspace/executeCommand` through `Backend::execution()` and `preparer_for`, with typed errors and redacted copy-as-cURL.
3. Keep one task per commit with the full AGENTS.md §5 verification suite.

## Gotchas learned this session
- `$dotenv NAME` uses a space, not `$dotenv.NAME`; the latter is parsed as an unknown system expression.
- A client advertising `workspace.configuration` causes a fetch at `initialize`; an unknown `didChangeConfiguration` payload causes a second one. Transcript tests must answer both before expecting shutdown.
- Clippy denies `similar_names` (`preparer` parameter vs `prepared` local) and `duration_suboptimal_units` (`Duration::from_millis(30_000)`); use `prepared_send` and `Duration::from_secs(30)`.
- Capability state must live in `SettingsStore`; `didChangeConfiguration` must not fetch from clients that never advertised the capability.
- The transcript helper now exposes the live `SettingsStore` via `Transcript::settings()` so refresh tests can await the spawned replacement.

## Unverified / assumptions
- WASM build (`wasm32-wasip2` target missing), Zed dev-extension install/UI behaviour, GitHub Actions execution.
- Nightly fuzz smoke (no nightly/cargo-fuzz/C++ compiler locally); real proxy/TLS endpoints.
- `NativeSystemProvider::local_offset_seconds` returns 0 (UTC). `$localDatetime` therefore follows UTC until a timezone source is pinned.
- Diagnostics still use an empty environment set; settings-backed environments are now used only by execution.

## Open questions for the human
- OQ-006: real repository URL placeholder remains in manifests/CHANGELOG links.
- OQ-007: optional dedicated security contact for `docs/SECURITY.md`.

## State of the build
cargo check: pass  clippy: pass  fmt: pass  tests: workspace suite green (28 LSP unit + 12 settings + 6 execution + 2 runtime + 4 configuration transcripts + 8 base transcripts, plus all other crates)  wasm build: fail locally (target missing)  deny: pass (root)  audit: pass (300 locked crates, no vulnerabilities)  fuzz smoke: CI only
