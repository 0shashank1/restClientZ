# STATE (keep under 60 lines; overwrite fields, don't append history)
Last updated: 2026-11-28T04:30:00Z by OpenCode Agent
Current milestone: M3 - Core variables/environments (M0/M1/M2 tags `m*-done`; DOC-1 complete)
Current task: M3-T5c - XPath extraction for XML bodies (done; next M3-T6)
Last green commit: current HEAD (M3-T5c; verified before the commit)
Baseline: green for all locally runnable checks; wasm + Zed UI + nightly fuzz smoke unverified locally

## Current task plan (M3-T5c, all done)
- Verified `xmloxide` 0.6.0: MIT, MSRV 1.81, published 2026-11-20, repo pushed 2026-11-25, XPath API read from crate source; `sxd-xpath` last published 2018 (rejected).
- Pinned `xmloxide = "=0.6.0"` with `default-features = false` (no CLI/clap); documented the XPath subset in code, SYNTAX.md and DECISIONS.md#D-045.
- Added `BodySelector::XPath`, parse-time validation and lazy evaluation for node sets, attribute values and scalar results.
- Added four tests (`//item/@id`, element text, scalar functions, sensitivity/typed errors); updated TASKS/STATE/CHANGELOG/ARCHITECTURE and ran full verification.

## Completed milestones / tasks
- M0/M1/M2 and their gates, plus DOC-1: done, individually committed and tagged `m0-done`, `m1-done`, `m2-done` (details in `docs/TASKS.md`).
- M3-T1 `f44eb80`, T2 `d1ef4de`, T3 `ceb1968`, T4 `bd761dd`, T5a `0d9e7cc`, T5b `4e4945e`, T5c is the current HEAD.
- Next: M3-T6 Resolver integration — precedence, unresolved-variable policy, masking and request-variable store wiring.

## Last verification (actual results, 2026-11-28, M3-T5c)
- `cargo check --workspace --all-targets` → clean.
- `cargo fmt --all -- --check` → clean (rustfmt 1.11.0).
- `cargo clippy --workspace --all-targets -- -D warnings` → clean (clippy 0.1.100).
- `cargo test --workspace` → 0 failed (48 core + 64 syntax + 3 snapshot + 2 proptest + 1 boundary); `cargo test --workspace --doc` → 0 failed.
- `cargo doc --workspace --no-deps` → clean (benign cdylib doc-test warning).
- `cargo deny check` and `cargo deny --manifest-path fuzz/Cargo.toml check` → `advisories ok, bans ok, licenses ok, sources ok`.
- `cargo audit` → pass: 1571 advisories loaded, 165 locked crates scanned, exit 0.
- Parser benchmark baseline: 434 µs (1k lines) / 4.38 ms (10k lines), within budget (D-038).
- Tree-sitter query and manifest checks are recorded in `docs/QA.md` §7; unchanged this task.

## Blockers
- None for local Rust checks.

## Unverified
- WASM build (`E0463`: `wasm32-wasip2` target not installed), Zed dev-extension install/UI behaviour, GitHub Actions execution.
- 60-second nightly fuzz smoke: no `rustup`/nightly/`cargo-fuzz`/C++ toolchain locally; CI fuzz job exists.

## Notes for next agent
- fmt/clippy: `/tmp/opencode/rust-tools/usr/bin`; cargo-deny: `/tmp/opencode/cargo-deny/cargo-deny-0.22.2-x86_64-unknown-linux-musl`; cargo-audit: `/tmp/opencode/cargo-audit/cargo-audit-x86_64-unknown-linux-musl-v0.23.0` (invoke as `cargo audit` with PATH prefixed).
- Language name must be exactly `HTTP (REST Client)` (D-004); Zed task/keymap syntax verified in D-015.
- Replace placeholder repository URL before publishing (OQ-006); security contact TBD (OQ-007).
