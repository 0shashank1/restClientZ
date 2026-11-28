# STATE (keep under 60 lines; overwrite fields, don't append history)
Last updated: 2026-11-28T09:05:00Z by OpenCode Agent
Current milestone: M6 - LSP execution (M0-M5 tagged `m0-done`…`m5-done`)
Current task: M6-T5 - executeCommand dispatch done; next M6-T6 (ResponsePresenter document strategy)
Last green commit: current HEAD (M6-T5; workspace check/fmt/clippy/tests/deny/audit green)
Baseline: green for all locally runnable checks; wasm + Zed UI + GitHub Actions + nightly fuzz smoke unverified locally

## Current task plan (M6-T5, all done)
- `dispatch.rs` parses the five lens argument shapes into typed commands with fixed `-32601`/`-32602` errors (D-061).
- `Backend::execute_command` spawns sends off-loop through `ExecutionService`; cancel, redacted copy-as-cURL and cached-response summary are dispatched.
- Transcript helper can inject a scripted transport and expose the live execution service; 5 new transcripts pass.
- Full workspace check/fmt/clippy `-D warnings`/tests/deny/audit green.

## Completed milestones / tasks
- M0/M1/M2/M3 gates: done, tagged `m0-done`, `m1-done`, `m2-done`, `m3-done`.
- M4: T0 `47448e2` … T9 `60d946f`, GATE `98b19b3`; tagged `m4-done` (merge `10cf13e` adds no content).
- M5: T0 `666a99a`, T1 `34809dc`, T2 `713ff01`, T3 `36b9cc0`, T4 `0ea2588`, T5 `fb79a3f`, T6 `7e5b690`, T7 `f063b92`, GATE `0907484`; tagged `m5-done`.
- M5-GATE verification: clean clone at `f063b92` passed check/fmt/clippy/tests/docs/doc-tests/root+fuzz deny/audit; 24 LSP unit tests + 6 LSP transcripts pass.
- M6: T0 `41f2cb1`, T1 `2eab482`, T2 `e34a2ba`, T3 `3c40c8c`, T4 `ba1a401`, T5 current HEAD; next M6-T6.

## Last verification (actual results, 2026-11-28, M6-T5 working tree)
- `cargo check --workspace --all-targets` → clean.
- `cargo fmt --all -- --check` → clean.
- `cargo clippy --workspace --all-targets -- -D warnings` → clean after renaming a cURL local, using `let...else` for argument parsing and taking `&ExecutionError` in the mapper.
- `cargo test --workspace` → 0 failed (all crate unit, integration, transcript and proptest binaries green; LSP now 37 unit tests and 5 new execute-command transcripts).
- `cargo deny check` → advisories ok, bans ok, licenses ok, sources ok.
- `cargo audit` → 1571 advisories, 300 locked crates, exit 0 (no vulnerabilities).
- `cargo doc`/doc-tests/fuzz smoke/wasm build are milestone-gate or CI-only checks and were not rerun for this task.

## Blockers
- None for local Rust checks. Nightly fuzz smoke cannot run locally (no rustup/nightly/cargo-fuzz/C++ compiler); CI covers it.

## Unverified
- WASM build (`wasm32-wasip2` target missing), Zed dev-extension install/UI behaviour, GitHub Actions execution.
- Real proxy server, real remote TLS endpoint, Zed task execution.
- `allowExternalFiles` is documented but not wired; file includes currently reject every workspace escape.

## Notes for next agent
- `crates/restclient-cli/tests/cli_e2e.rs` spawns `env!("CARGO_BIN_EXE_restclient")` via `spawn_blocking`; reuse that pattern for future CLI tests.
- CLI modules use `pub(crate)` because binary crates trigger `unreachable_pub` on `pub`; workspace lints deny clippy warnings.
- fmt/clippy: `/tmp/opencode/rust-tools/usr/bin`; cargo-deny: `/tmp/opencode/cargo-deny/cargo-deny-0.22.2-x86_64-unknown-linux-musl`; cargo-audit: `/tmp/opencode/cargo-audit/cargo-audit-x86_64-unknown-linux-musl-v0.23.0`.
- Language name must be exactly `HTTP (REST Client)` (D-004); repository URL is still a placeholder (OQ-006).
