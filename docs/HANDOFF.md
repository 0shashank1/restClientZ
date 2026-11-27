# HANDOFF
Updated: 2026-11-28T05:30:00Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: current HEAD (M3-T7)

## Where we are
Milestone: M3 - Core variables/environments/request variables   Task: M3-T7 - Fuzz/proptests   Status: done
M0/M1/M2 gates are closed with local tags `m0-done`, `m1-done`, `m2-done`; M3 tasks T1-T7 are ticked. The next step is M3-GATE.

## What I just did (facts only)
- Added `fuzz/fuzz_targets/variable_interpolation.rs`: first input byte selects template interpolation, JSONPath against a fixed JSON store or XPath against a fixed XML store; checks spans, mask invariants and non-empty typed diagnostics (D-047).
- Added `crates/restclient-core/tests/resolver_properties.rs` with four `proptest` properties at 256 cases each: no interpolation leakage, cyclic graphs terminate in `Cycle`/`RecursionLimit`, sensitive environment names are masked, public names display verbatim.
- Added core dev-dependency `proptest = 1.12.0` (the pin already used by `restclient-syntax`) and a `restclient-core` path dependency to the fuzz crate; both lockfiles were refreshed.
- Added `BSD-3-Clause` to `deny.toml` after the fuzz graph exposed `encoding_rs` via `xmloxide`; root and fuzz `deny check` are green again.
- Updated `docs/TASKS.md`, `docs/STATE.md`, `docs/DECISIONS.md` (D-047), `docs/ARCHITECTURE.md`, `docs/QA.md`, `CHANGELOG.md` and this handoff.
- Full local verification is green: check, fmt, clippy `-D warnings`, workspace tests (58 core), doc-tests, `cargo doc`, root + fuzz `deny check`, `cargo audit` (165 locked crates).

## Half-finished / uncommitted
- None; tree is clean at the M3-T7 commit.

## Next 3 steps (concrete, in order)
1. Start M3-GATE: re-read its acceptance criteria in `docs/TASKS.md` and confirm every M3 task is ticked.
2. Re-run the full suite on a clean checkout (`git stash -u` sanity check or fresh clone), including both `deny check` invocations and `cargo audit`; record the commit hash and output summary beside the gate.
3. Refresh `CHANGELOG.md`, `docs/ARCHITECTURE.md`, `docs/STATE.md` and this handoff, then create a local `m3-done` tag. Do not publish anything.

## Gotchas learned this session
- Root `cargo deny check` did not report the `encoding_rs` license; the fuzz lockfile did because the fuzz crate now depends on `restclient-core`. Keep both checks in the gate.
- With no C++ compiler, the fuzz target was type-checked through a temporary `libfuzzer-sys` macro stub under `/tmp/opencode/fuzz-typecheck`; this is not a real fuzz smoke.
- `ProptestConfig` comes from `proptest::prelude`, and `masked()` returns a temporary `Cow` that must be bound before `prop_assert_eq!`/`assert_eq!`.
- Clippy pedantic rejects `format!`-collect and `push_str(&format!(...))`; use `writeln!` with `std::fmt::Write` in generated fixtures.

## Unverified / assumptions
- 60-second nightly fuzz smoke for both targets: no nightly, cargo-fuzz or C++ toolchain locally; CI `fuzz-smoke` job exists.
- WASM build: local `wasm32-wasip2` target missing (`E0463`, D-006); CI job exists.
- Zed dev-extension install and all UI behaviour: no Zed binary in this environment.
- GitHub Actions execution: workflows are YAML-verified only.

## Open questions for the human
- OQ-006: real repository URL (placeholder `https://github.com/example/restclientzed` remains in `extension.toml` and `CHANGELOG.md`) — must be resolved before any publishing.
- OQ-007: optional dedicated security contact for `docs/SECURITY.md`.

## State of the build
cargo check: pass  clippy: pass  fmt: pass  tests: workspace suite green (54 core unit + 4 core proptest + 64 syntax + 3 snapshot + 2 syntax proptest + 1 boundary)  wasm build: fail locally (target missing)  deny: pass (root and fuzz)  audit: pass  fuzz smoke: CI only  benchmarks: 434 µs / 4.38 ms
