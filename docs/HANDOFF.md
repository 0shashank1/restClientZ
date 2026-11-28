# HANDOFF
Updated: 2026-11-28T07:45:00Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: current HEAD (M6-T2)

## Where we are
Milestone: M6 - LSP execution   Task: M6-T2 - execution service   Status: done
M0-M5 gates are closed and tagged locally (`m0-done`…`m5-done`). M6-T0…T2 are done; next task is M6-T3 (native transport and settings wiring).

## What I just did (facts only)
- Added `crates/restclient-lsp/src/execution.rs`: `ExecutionService` over the injected `Transport` seam with per-id cancellation tokens, a bounded record FIFO and value-free typed errors (D-058).
- `ExecutionRecord` has a hand-written `Debug` that prints only status, size, truncation and timing; URLs, headers and bodies are never formatted.
- Added `tests/execution.rs` (6 tests) using `MockTransport` and a slow cooperatively cancellable transport; no network is used.
- Full workspace check, fmt `--check`, clippy `-D warnings`, tests, `deny check` and `audit` are green (300 locked crates, no vulnerabilities).

## Half-finished / uncommitted
- No half-done feature work. M6-T3 and later M6 tasks are not started.

## Next 3 steps (concrete, in order)
1. M6-T3: wire `ReqwestTransport`, map settings into `SendOptions` and add `workspace/didChangeConfiguration` refresh using the D-057 fetch path.
2. M6-T4: advertise code lens / command capabilities and emit UTF-16 request lenses.
3. Keep one task per commit with the full AGENTS.md §5 verification suite.

## Gotchas learned this session
- `ls-types 0.0.6` `Uri::to_file_path()` returns `Option<Cow<Path>>`, not a `Result`; use `.map(Cow::into_owned)`.
- `EnvironmentSet::lookup` only checks the active environment and `$shared`; named environments need `activate()` or direct iteration in tests.
- Clippy denies `struct_excessive_bools` for the settings struct and `assert!(x.is_empty())` in tests; both are handled with a documented allow / `assert_eq!`.
- A capability-gated configuration fetch is essential: sending `workspace/configuration` unconditionally breaks clients (and the M5 transcript harness) that do not answer it.
- `PrepareError` is `#[non_exhaustive]`; mapping it to stable codes needs a wildcard arm.
- Clippy also rejects `assert!(records.is_empty())`; use `assert_eq!(..., Vec::new())`.

## Unverified / assumptions
- WASM build (`wasm32-wasip2` target missing), Zed dev-extension install/UI behaviour, GitHub Actions execution.
- Nightly fuzz smoke (no nightly/cargo-fuzz/C++ compiler locally); real proxy/TLS endpoints.
- Diagnostics still use an empty environment set; settings-backed environments are available through `SettingsStore` but are not yet consumed by diagnostics or execution.

## Open questions for the human
- OQ-006: real repository URL placeholder remains in manifests/CHANGELOG links.
- OQ-007: optional dedicated security contact for `docs/SECURITY.md`.

## State of the build
cargo check: pass  clippy: pass  fmt: pass  tests: workspace suite green (19 CLI unit + 6 CLI e2e + 54 core unit + 4 core proptest + 35 http unit + 11 transport integration + 5 format integration + 3 curl integration + 64 syntax + 3 snapshot + 2 syntax proptest + 1 boundary + 24 LSP unit + 10 settings unit + 6 execution unit + 8 LSP transcripts)  wasm build: fail locally (target missing)  deny: pass (root)  audit: pass (300 locked crates, no vulnerabilities)  fuzz smoke: CI only
