# STATE (keep under 60 lines; overwrite fields, don't append history)
Last updated: 2026-11-28T08:42:00Z by OpenCode Agent
Current milestone: M7 - WASM binary management (M0-M6 tagged `m0-done`…`m6-done`)
Current task: M7-T6 - done; next M7-T7 (user documentation)
Last green commit: current HEAD (M7-T6; full suite green)
Baseline: green for all locally runnable checks; wasm + Zed UI + GitHub Actions + nightly fuzz smoke unverified locally

## Current task plan (M7-T6, all done)
- `.github/workflows/release.yml` (D-071) creates a release, builds 8 targets, uploads exact D-067 assets and a combined `SHA256SUMS`; all actions are SHA-pinned and releases use preinstalled `gh`.
- `scripts/package_release.py` owns naming/packaging/checksums with 4 Python tests; `src/platform.rs` test asserts the workflow mirrors the contract.
- PyYAML parse, Python tests, workspace check/fmt/clippy/tests (318 passed, 0 failed) green. GitHub Actions/cross builds remain CI-only.

## Completed milestones / tasks
- M0/M1/M2/M3 gates: done, tagged `m0-done`, `m1-done`, `m2-done`, `m3-done`.
- M4: T0 `47448e2` … T9 `60d946f`, GATE `98b19b3`; tagged `m4-done` (merge `10cf13e` adds no content).
- M5: T0 `666a99a`, T1 `34809dc`, T2 `713ff01`, T3 `36b9cc0`, T4 `0ea2588`, T5 `fb79a3f`, T6 `7e5b690`, T7 `f063b92`, GATE `0907484`; tagged `m5-done`.
- M5-GATE verification: clean clone at `f063b92` passed check/fmt/clippy/tests/docs/doc-tests/root+fuzz deny/audit; 24 LSP unit tests + 6 LSP transcripts pass.
- M6: T0 `41f2cb1`, T1 `2eab482`, T2 `e34a2ba`, T3 `3c40c8c`, T4 `ba1a401`, T5 `e5e3cae`, T6 `24ac23d`, T7 `ccc8b9f` (merged as `2a63376`), T8 `f1a8e62`, T9 `be24600`, GATE `ef91661`; tagged `m6-done`. M7-T0 `213b457`, T1 `ddb0a37`, T2 `0a5c7f3`, T3 `bdcc471`, T4 `99a0ead`, T5 `9f4d77a`, T6 current HEAD; next M7-T7.

## Last verification (actual results, 2026-11-28, M7-T6 working tree)
- `cargo check --workspace --all-targets` → clean.
- `cargo fmt --all -- --check` → clean.
- `cargo clippy --workspace --all-targets -- -D warnings` → clean.
- `cargo test --workspace` → 318 passed, 0 failed; 41 LSP unit + 43 LSP integration/protocol + 27 extension tests.
- `python3 -c 'import yaml; ...'` → release.yml parsed (create-release, build, checksums); `python3 -m unittest` in `scripts/` → 4 passed.
- `cargo deny check` (root + fuzz) → advisories ok, bans ok, licenses ok, sources ok.
- `cargo audit` → 1571 advisories, 306 locked crates, exit 0 (no vulnerabilities).
- Prior M6-GATE clean clone at `be24600` also passed docs, doc-tests, root + fuzz deny and audit (300 crates).
- Nightly fuzz smoke and WASM build are CI-only here (no nightly/target); first clean-clone attempt hit tmpfs "No space left on device" during linking, rerun with `CARGO_TARGET_DIR` under `/home` passed.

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
