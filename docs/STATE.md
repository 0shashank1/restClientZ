# STATE (keep under 60 lines; overwrite fields, don't append history)
Last updated: 2026-11-27T16:11:07Z by OpenCode Agent
Current milestone: M0 - Scaffold & verified facts (GATE COMPLETE, tag `m0-done`)
Current task: M1-T1 - Pin tree-sitter HTTP grammar (next; not started)
Last green commit: 19d01fb (M0-T7); M0-GATE verified green and committed in this task
Baseline: green for all locally runnable checks; wasm + cargo audit unverified locally

## Current task plan
- M0-T1 … M0-T7: done, committed individually (see git log).
- M0-GATE: refresh CHANGELOG/ARCHITECTURE/HANDOFF, tick gate, commit, tag `m0-done`. [done]
- M1: M1-T1 grammar pin is already decided (D-012); then queries/snippets and M1-GATE.

## Last verification (actual results, 2026-11-27)
- `cargo check --workspace --all-targets` → clean.
- `cargo fmt --all -- --check` → clean (rustfmt 1.11.0, extracted from local RPM).
- `cargo clippy --workspace --all-targets -- -D warnings` → clean (clippy 0.1.100).
- `cargo test --workspace` → 0 failed across six targets; `cargo test --workspace --doc` → 0 failed.
- `cargo doc --workspace --no-deps` → clean (benign cdylib doc-test warning).
- `cargo deny check` → `advisories ok, bans ok, licenses ok, sources ok`; 2 duplicate-version warnings.
- `cargo audit` → FAILED locally: advisory DB fetch timed out; CI workflow will retry.
- `cargo build --release --target wasm32-wasip2 -p restclient-ext` → FAILED locally: E0463, target not installed (D-006); CI job added.
- YAML parse: `.github/workflows/ci.yml` 7 jobs, `audit.yml` 1 job.

## Blockers
- None for local Rust checks.

## Unverified
- WASM build, Zed dev-extension install/UI behaviour, GitHub Actions execution.
- `cargo audit` advisory database fetch.
- Fuzz smoke (no targets until M2-T8; CI job skips gracefully).

## Notes for next agent
- fmt/clippy binaries: `/tmp/opencode/rust-tools/usr/bin` (prepend to PATH).
- cargo-deny: `/tmp/opencode/cargo-deny/cargo-deny-0.22.2-x86_64-unknown-linux-musl/cargo-deny`.
- cargo-audit: `/tmp/opencode/cargo-audit/cargo-audit-x86_64-unknown-linux-musl-v0.23.0/cargo-audit`.
- M1 language name must be exactly `HTTP (REST Client)` (D-004); do not use plain `HTTP`.
- Replace placeholder repository URL before publishing (OQ-006).
