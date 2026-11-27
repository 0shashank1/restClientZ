# HANDOFF
Updated: 2026-11-27T23:15:00Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: 989f900 (M2-T9; M2-GATE follows)

## Where we are
Milestone: M3 - Core variables/environments/request variables   Task: M3-TN - expand M3 from `prompt.md` §11   Status: not started
Previous milestone: M2 closed at `m2-done`; gate evidence recorded in `docs/TASKS.md`.

## What I just did (facts only)
- M2-T8c (`44d3943`) added the independent `fuzz/` workspace and `parse_document` target; M2-T9 (`989f900`) added criterion 1k/10k benchmarks (434 µs / 4.38 ms, both inside budget).
- M2-GATE evidence: all M2 tasks ticked; full suite green in-tree and in a fresh clone of `989f900`; root and fuzz `cargo deny check` plus `cargo audit` green.
- Updated `CHANGELOG.md` (Verified in M2), `docs/ARCHITECTURE.md` (M0+M1+M2 status), `docs/STATE.md`, `docs/TASKS.md` and this handoff.
- Local tag `m2-done` created after the gate commit; no publishing performed.

## Half-finished / uncommitted
- M2-GATE documentation refresh and tag; no source changes pending.

## Next 3 steps (concrete, in order)
1. Commit the M2-GATE docs refresh and create the local `m2-done` tag if it is not already present.
2. Expand M3 from `prompt.md` §11 into `M3-T1…` tasks in `docs/TASKS.md` and commit as `docs(tasks): expand M3`.
3. Start the first M3 task: read the relevant `prompt.md` section, add tests first, then implement the pure variable/environment resolver in `restclient-core`.

## Gotchas learned this session
- `criterion::black_box` is deprecated in 0.8.2; use `std::hint::black_box`. Clippy also requires a trailing `;` on `b.iter(...)` statements.
- `cargo deny --manifest-path fuzz/Cargo.toml check` works; putting `--manifest-path` after `check` does not.
- A fresh-clone verification with `CARGO_TARGET_DIR=/tmp/opencode/restclientzed-clean-target` costs about 26 s and gives a clean-checkout signal without touching the working tree.
- fmt/clippy binaries are not on the default PATH: prepend `/tmp/opencode/rust-tools/usr/bin`.

## Unverified / assumptions
- 60-second nightly fuzz smoke: no nightly, cargo-fuzz or C++ compiler locally; CI `fuzz-smoke` job is configured and now has a real target.
- WASM build: local `wasm32-wasip2` target missing (`E0463`, D-006); CI job exists.
- Zed dev-extension install and all UI behaviour: no Zed binary in this environment.
- GitHub Actions execution: workflows are YAML-verified only.

## Open questions for the human
- OQ-006: real repository URL (placeholder `https://github.com/example/restclientzed` remains in `extension.toml` and `CHANGELOG.md`) — must be resolved before any publishing.
- OQ-007: optional dedicated security contact for `docs/SECURITY.md`.

## State of the build
cargo check: pass (in tree and fresh clone)  clippy: pass  fmt: pass  tests: workspace suite green (64 unit + 3 snapshot + 2 proptest + 1 boundary)  wasm build: fail locally (target missing)  deny: pass (root and fuzz)  audit: pass  fuzz smoke: CI only  benchmarks: 434 µs / 4.38 ms
