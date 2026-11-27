# STATE (keep under 60 lines; overwrite fields, don't append history)
Last updated: 2026-11-28T05:40:00Z by OpenCode Agent
Current milestone: M3 - Core variables/environments (M0-M3 complete; tags `m0-done`…`m3-done`)
Current task: M3-GATE - Milestone gate (done; next M4 expansion)
Last green commit: current HEAD (M3-GATE; clean-clone verified before the commit)
Baseline: green for all locally runnable checks; wasm + Zed UI + nightly fuzz smoke unverified locally

## Current task plan (M3-GATE, all done)
- Confirmed every M3 task T1-T7 was ticked and the tree was clean; core contains no unsafe code, debug prints or TODOs.
- Cloned `078018c` to `/tmp/opencode/restclientzed-m3-gate` and ran the full suite from scratch, including both deny checks and audit.
- Recorded the gate evidence in `docs/TASKS.md`, added `Verified in M3` to `CHANGELOG.md`, and aligned `docs/ARCHITECTURE.md` with the completed resolver.
- Committed the gate and created a local `m3-done` tag; no publishing was performed.

## Completed milestones / tasks
- M0/M1/M2 gates: done, individually committed and tagged `m0-done`, `m1-done`, `m2-done`.
- M3-T1 `f44eb80`, T2 `d1ef4de`, T3 `ceb1968`, T4 `bd761dd`, T5a `0d9e7cc`, T5b `4e4945e`, T5c `2986f50`, T6 `69549c9`, T7 `078018c`; M3-GATE is the current HEAD and is tagged `m3-done`.
- Next: M4-TN — expand M4 from `prompt.md` §11 in `docs/TASKS.md` and commit as `docs(tasks): expand M4` before starting any M4 implementation.

## Last verification (actual results, 2026-11-28, M3-GATE, clean clone)
- `cargo check --workspace --all-targets` → clean.
- `cargo fmt --all -- --check` → clean (rustfmt 1.11.0).
- `cargo clippy --workspace --all-targets -- -D warnings` → clean (clippy 0.1.100).
- `cargo test --workspace` → 0 failed (54 core unit + 4 core proptest + 64 syntax + 3 snapshot + 2 syntax proptest + 1 boundary); `cargo test --workspace --doc` → 0 failed.
- `cargo doc --workspace --no-deps` → clean (benign cdylib doc-test warning).
- `cargo deny check` and `cargo deny --manifest-path fuzz/Cargo.toml check` → `advisories ok, bans ok, licenses ok, sources ok`.
- `cargo audit` → pass: 1571 advisories loaded, 165 locked crates scanned, exit 0.
- Fuzz bodies were type-checked locally; the 60-second nightly smoke remains CI-only.
- Parser benchmark baseline: 434 µs (1k lines) / 4.38 ms (10k lines), within budget (D-038).

## Blockers
- None for local Rust checks. The 60-second nightly fuzz smoke cannot run locally (no rustup/nightly/cargo-fuzz/C++ compiler); CI covers it.

## Unverified
- WASM build (`E0463`: `wasm32-wasip2` target not installed), Zed dev-extension install/UI behaviour, GitHub Actions execution.
- Real 60-second fuzz smoke for both targets; local fuzz `cargo check` fails before Rust compilation because `c++` is missing.

## Notes for next agent
- fmt/clippy: `/tmp/opencode/rust-tools/usr/bin`; cargo-deny: `/tmp/opencode/cargo-deny/cargo-deny-0.22.2-x86_64-unknown-linux-musl`; cargo-audit: `/tmp/opencode/cargo-audit/cargo-audit-x86_64-unknown-linux-musl-v0.23.0` (invoke as `cargo audit` with PATH prefixed).
- A fresh clone has no `fuzz/Cargo.lock`; generate it with `cargo metadata --manifest-path fuzz/Cargo.toml --format-version 1` before `cargo deny --manifest-path fuzz/Cargo.toml check`.
- Language name must be exactly `HTTP (REST Client)` (D-004); Zed task/keymap syntax verified in D-015.
- Replace placeholder repository URL before publishing (OQ-006); security contact TBD (OQ-007).
