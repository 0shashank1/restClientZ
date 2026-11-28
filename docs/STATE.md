# STATE (keep under 60 lines; overwrite fields, don't append history)
Last updated: 2026-11-28T13:35:00Z by OpenCode Agent
Current milestone: M8 - Completion/hover/navigation/code actions (M0-M7 tagged `m0-done`…`m7-done`)
Current task: M8-T4 - definition/references/rename (not started)
Last green commit: current HEAD (M8-T3; full suite green)
Baseline: green for all locally runnable checks; wasm + Zed UI + GitHub Actions + nightly fuzz smoke unverified locally

## Current task plan (M8-T4, not started)
- Verify pinned `DefinitionParams`/`ReferenceParams`/`RenameParams`/`PrepareRenameParams` APIs and advertise the three providers only with handlers.
- Resolve file variables and `# @name` declarations from the document through `LineIndex` UTF-16 ranges; rename must use deterministic duplicate handling and value-free labels.
- Add golden transcripts for definition/references/rename plus prepare failure.

## Completed milestones / tasks
- M0/M1/M2/M3 gates: done, tagged `m0-done`, `m1-done`, `m2-done`, `m3-done`.
- M4: T0 `47448e2` … T9 `60d946f`, GATE `98b19b3`; tagged `m4-done` (merge `10cf13e` adds no content).
- M5: T0 `666a99a`, T1 `34809dc`, T2 `713ff01`, T3 `36b9cc0`, T4 `0ea2588`, T5 `fb79a3f`, T6 `7e5b690`, T7 `f063b92`, GATE `0907484`; tagged `m5-done`.
- M5-GATE verification: clean clone at `f063b92` passed check/fmt/clippy/tests/docs/doc-tests/root+fuzz deny/audit; 24 LSP unit tests + 6 LSP transcripts pass.
- M6: T0 `41f2cb1`, T1 `2eab482`, T2 `e34a2ba`, T3 `3c40c8c`, T4 `ba1a401`, T5 `e5e3cae`, T6 `24ac23d`, T7 `ccc8b9f` (merged as `2a63376`), T8 `f1a8e62`, T9 `be24600`, GATE `ef91661`; tagged `m6-done`. M7-T0 `213b457`, T1 `ddb0a37`, T2 `0a5c7f3`, T3 `bdcc471`, T4 `99a0ead`, T5 `9f4d77a`, T6 `7acfdda`, T7 `8cb9f5b`, GATE `fc803cc`; tagged `m7-done` (no push). M8-TN `f2a66a5`, T1 `e140f64`, T2 `23567ed`, T3 current HEAD; next M8-T4.

## Last verification (actual results, 2026-11-28, M8-T3 commit)
- Prior M7-GATE clean clone at `c4d46b5` passed docs, doc-tests, root + fuzz deny and audit (recorded in TASKS).
- `cargo check --workspace --all-targets` → clean.
- `cargo fmt --all -- --check` → clean.
- `cargo clippy --workspace --all-targets -- -D warnings` → clean.
- `cargo test --workspace` → 344 passed, 0 failed; 60 LSP unit + 49 LSP integration/protocol + 27 extension tests. Doc-tests clean at M7-GATE (cdylib warning only).
- `cargo doc --workspace --no-deps` → clean; `cargo test --workspace --doc` → 0 failed.
- `python3 -c 'import yaml; ...'` → release.yml parsed (create-release, build, checksums); `python3 -m unittest` in `scripts/` → 4 passed.
- `cargo deny check` (root + fuzz) → advisories ok, bans ok, licenses ok, sources ok (M8-T2 logs: `m8-t2-deny.log`, `m8-t2-deny-fuzz.log`).
- `cargo audit` → 1571 advisories, 306 locked crates, exit 0 (no vulnerabilities); M8-T2 log `m8-t2-audit.log`; M7-GATE retry log `m7-gate-audit-retry.log`.
- `cargo bench -p restclient-lsp --bench completion_bench -- --quick` → 5k-line completion ~204 µs mean / ~180 µs p95; debug p95 test 776.729 µs.
- No dependency changes in M8-T3, so deny/audit results from M8-T2 remain applicable; golden hover log: `target/agent-logs/m8-t3-hover-transcript.log`.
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
