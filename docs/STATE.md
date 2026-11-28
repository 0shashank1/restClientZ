# STATE (keep under 60 lines; overwrite fields, don't append history)
Last updated: 2026-11-28T14:30:00Z by OpenCode Agent
Current milestone: M8 - Completion/hover/navigation/code actions (M0-M7 tagged `m0-done`…`m7-done`)
Current task: M8-T5 - code actions (not started)
Last green commit: current HEAD (M8-T4; full suite green)
Baseline: green for all locally runnable checks; wasm + Zed UI + GitHub Actions + nightly fuzz smoke unverified locally

## Current task plan (M8-T5, not started)
- Verify pinned `CodeActionParams`/`CodeAction`/`CodeActionResponse` APIs and advertise `codeActionProvider` only with the handler.
- Expose send/copy-as-cURL/cancel/open-last-response, environment switching and extract-to-file-variable using existing dispatch validation and value-free titles.
- Add unit tests and golden transcripts proving action arguments match `dispatch.rs` and no secret values appear.

## Completed milestones / tasks
- M0/M1/M2/M3 gates: done, tagged `m0-done`, `m1-done`, `m2-done`, `m3-done`.
- M4: T0 `47448e2` … T9 `60d946f`, GATE `98b19b3`; tagged `m4-done` (merge `10cf13e` adds no content).
- M5: T0 `666a99a`, T1 `34809dc`, T2 `713ff01`, T3 `36b9cc0`, T4 `0ea2588`, T5 `fb79a3f`, T6 `7e5b690`, T7 `f063b92`, GATE `0907484`; tagged `m5-done`.
- M5-GATE verification: clean clone at `f063b92` passed check/fmt/clippy/tests/docs/doc-tests/root+fuzz deny/audit; 24 LSP unit tests + 6 LSP transcripts pass.
- M6: T0 `41f2cb1`, T1 `2eab482`, T2 `e34a2ba`, T3 `3c40c8c`, T4 `ba1a401`, T5 `e5e3cae`, T6 `24ac23d`, T7 `ccc8b9f` (merged as `2a63376`), T8 `f1a8e62`, T9 `be24600`, GATE `ef91661`; tagged `m6-done`.
- M7: T0 `213b457`, T1 `ddb0a37`, T2 `0a5c7f3`, T3 `bdcc471`, T4 `99a0ead`, T5 `9f4d77a`, T6 `7acfdda`, T7 `8cb9f5b`, GATE `fc803cc`; tagged `m7-done` (no push).
- M8-TN `f2a66a5`, T1 `e140f64`, T2 `23567ed`, T3 `74544ff`, T4 current HEAD; next M8-T5.

## Last verification (actual results, 2026-11-28, M8-T4 commit)
- `cargo check --workspace --all-targets` → clean.
- `cargo fmt --all -- --check` → clean.
- `cargo clippy --workspace --all-targets -- -D warnings` → clean.
- `cargo test --workspace` → 352 passed, 0 failed; 67 LSP unit + 50 LSP integration/protocol + 27 extension tests.
- `cargo doc --workspace --no-deps` → clean; `cargo test --workspace --doc` → 0 failed.
- No dependency changes in M8-T4; root + fuzz `deny check` and `cargo audit` results from M8-T2 remain applicable.
- Logs: `target/agent-logs/m8-t4-tests.log`, `target/agent-logs/m8-t4-nav-transcript.log`, `target/agent-logs/m8-t4-doc.log`.
- Nightly fuzz smoke and WASM build are CI-only here (no nightly/target); use `CARGO_TARGET_DIR` under `/home` — `/tmp` is a 7.7G tmpfs that exhausted linking in an earlier run.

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
- LSP transcript helper `recv_until` answers progress/create and showDocument requests; use `recv_response_with_events` when asserting interleaved notifications.
- `window/workDoneProgress/cancel` notifications are not handled; cancellation is via the `restclient.cancel {id}` lens/command (D-064).
- Big LSP test functions trip clippy `too_many_lines` (100): split into focused async helpers like `tests/full_execution.rs`.
