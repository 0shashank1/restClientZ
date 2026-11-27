# STATE (keep under 60 lines; overwrite fields, don't append history)
Last updated: 2026-11-28T05:30:00Z by OpenCode Agent
Current milestone: M3 - Core variables/environments (M0/M1/M2 tags `m*-done`; DOC-1 complete)
Current task: M3-T7 - Variable-interpolation fuzz/proptests (done; next M3-GATE)
Last green commit: current HEAD (M3-T7; verified before the commit)
Baseline: green for all locally runnable checks; wasm + Zed UI + nightly fuzz smoke unverified locally

## Current task plan (M3-T7, all done)
- Re-read `prompt.md` §9.3/§9.4 and the parser fuzz/proptest patterns; kept the fuzz crate independent of the stable workspace.
- Added the `variable_interpolation` target with three modes: template interpolation with both policies, JSONPath against a fixed JSON store and XPath against a fixed XML store.
- Added four resolver proptests (256 cases each) for no leakage, cyclic-graph termination, sensitive masking and public values.
- Allowed `BSD-3-Clause` in `deny.toml` for `encoding_rs` reached through `xmloxide` in the fuzz graph; recorded the strategy and local limitations in D-047.
- Updated TASKS/STATE/CHANGELOG/ARCHITECTURE/QA/HANDOFF and ran the full verification suite.

## Completed milestones / tasks
- M0/M1/M2 and their gates, plus DOC-1: done, individually committed and tagged `m0-done`, `m1-done`, `m2-done` (details in `docs/TASKS.md`).
- M3-T1 `f44eb80`, T2 `d1ef4de`, T3 `ceb1968`, T4 `bd761dd`, T5a `0d9e7cc`, T5b `4e4945e`, T5c `2986f50`, T6 `69549c9`.
- M3-T7 is the current HEAD; all M3 tasks through T7 are ticked.
- Next: M3-GATE — all P0 variable forms typed, cycles never hang, secrets masked, pure crate verified, full suite and both deny checks green on a clean checkout.

## Last verification (actual results, 2026-11-28, M3-T7)
- `cargo check --workspace --all-targets` → clean.
- `cargo fmt --all -- --check` → clean (rustfmt 1.11.0).
- `cargo clippy --workspace --all-targets -- -D warnings` → clean (clippy 0.1.100).
- `cargo test --workspace` → 0 failed (54 core unit + 4 core proptest + 64 syntax + 3 snapshot + 2 syntax proptest + 1 boundary); `cargo test --workspace --doc` → 0 failed.
- `cargo doc --workspace --no-deps` → clean (benign cdylib doc-test warning).
- `cargo deny check` and `cargo deny --manifest-path fuzz/Cargo.toml check` → `advisories ok, bans ok, licenses ok, sources ok` after adding `BSD-3-Clause`.
- `cargo audit` → pass: 1571 advisories loaded, 165 locked crates scanned, exit 0.
- Fuzz target local status: Rust body type-checked with a temporary `libfuzzer-sys` stub and run over ten deterministic samples; real `cargo +nightly fuzz run` is CI-only.
- Parser benchmark baseline: 434 µs (1k lines) / 4.38 ms (10k lines), within budget (D-038); unchanged this task.

## Blockers
- None for local Rust checks. The 60-second nightly fuzz smoke cannot run locally (no rustup/nightly/cargo-fuzz/C++ compiler); CI covers it.

## Unverified
- WASM build (`E0463`: `wasm32-wasip2` target not installed), Zed dev-extension install/UI behaviour, GitHub Actions execution.
- Real 60-second fuzz smoke for both targets; local `cargo check --manifest-path fuzz/Cargo.toml --bins` fails before Rust compilation because `c++` is missing.

## Notes for next agent
- fmt/clippy: `/tmp/opencode/rust-tools/usr/bin`; cargo-deny: `/tmp/opencode/cargo-deny/cargo-deny-0.22.2-x86_64-unknown-linux-musl`; cargo-audit: `/tmp/opencode/cargo-audit/cargo-audit-x86_64-unknown-linux-musl-v0.23.0` (invoke as `cargo audit` with PATH prefixed).
- Language name must be exactly `HTTP (REST Client)` (D-004); Zed task/keymap syntax verified in D-015.
- Replace placeholder repository URL before publishing (OQ-006); security contact TBD (OQ-007).
