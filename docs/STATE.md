# STATE (keep under 60 lines; overwrite fields, don't append history)
Last updated: 2026-11-28T12:35:00Z by OpenCode Agent
Current milestone: M9 - P1 features (M0-M8 tagged `m0-done`…`m8-done`)
Current task: M9-T0 - prompt variables with CLI/editor fallbacks (not started)
Last green commit: M9-TN expansion tree (hash after commit)
Baseline: green for all locally runnable checks; wasm + Zed UI + GitHub Actions + nightly fuzz smoke unverified locally

## Current task plan (M9-T0, not started)
- Verify the existing `Resolver::with_prompt` seam and CLI settings/env loading; add repeatable `--prompt NAME=VALUE` and stdin `NAME=VALUE` lines without logging values.
- Wire LSP prompt values from settings/environment only, keeping unresolved prompts blocked by default and values sensitive.
- Add unit + CLI integration tests, update README/SETTINGS/SYNTAX for the Zed prompt limitation, verify and commit separately.

## Completed milestones / tasks
- M0/M1/M2/M3 gates: done, tagged `m0-done`, `m1-done`, `m2-done`, `m3-done`.
- M4: T0 `47448e2` … T9 `60d946f`, GATE `98b19b3`; tagged `m4-done` (merge `10cf13e` adds no content).
- M5: T0 `666a99a`, T1 `34809dc`, T2 `713ff01`, T3 `36b9cc0`, T4 `0ea2588`, T5 `fb79a3f`, T6 `7e5b690`, T7 `f063b92`, GATE `0907484`; tagged `m5-done`.
- M5-GATE verification: clean clone at `f063b92` passed check/fmt/clippy/tests/docs/doc-tests/root+fuzz deny/audit; 24 LSP unit tests + 6 LSP transcripts pass.
- M6: T0 `41f2cb1`, T1 `2eab482`, T2 `e34a2ba`, T3 `3c40c8c`, T4 `ba1a401`, T5 `e5e3cae`, T6 `24ac23d`, T7 `ccc8b9f` (merged as `2a63376`), T8 `f1a8e62`, T9 `be24600`, GATE `ef91661`; tagged `m6-done`.
- M7: T0 `213b457`, T1 `ddb0a37`, T2 `0a5c7f3`, T3 `bdcc471`, T4 `99a0ead`, T5 `9f4d77a`, T6 `7acfdda`, T7 `8cb9f5b`, GATE `fc803cc`; tagged `m7-done` (no push).
- M8-TN `f2a66a5`, T1 `e140f64`, T2 `23567ed`, T3 `74544ff`, T4 `4e9653a`, T5 `8d46c8d`, T6 `41160d3`, T7 `540d930`, GATE tagged `m8-done`; next M9-TN.
- M8-GATE: clean clone `540d930` passed check/fmt/clippy/tests/docs/doc-tests (362 passed, 0 failed), root + fuzz deny, audit, 4 packaging tests and release.yml YAML parse. No push.

## Last verification (actual results, 2026-11-28, M8-GATE)
- Clean clone at `540d930`: `cargo check --workspace --all-targets`, `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` → clean.
- `cargo test --workspace` → 362 passed, 0 failed (includes `tests/m8_corpus.rs`); `cargo doc --workspace --no-deps` → clean; `cargo test --workspace --doc` → 0 failed.
- `cargo bench -p restclient-lsp --bench completion_bench -- --sample-size 10 --measurement-time 1 --warm-up-time 1` → 198.12 µs mean, 173.58 µs p95; no >20% regression from ~204/~180 µs baseline.
- Root + fuzz `cargo deny check` → `advisories ok, bans ok, licenses ok, sources ok`; `cargo audit` → exit 0, 306 crates, 1571 advisories.
- Logs: `target/agent-logs/m8-gate-clean-{check,fmt,clippy,tests,doc,doc-tests,deny-root,deny-fuzz,audit,packaging}.log`.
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
