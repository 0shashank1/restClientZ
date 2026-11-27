# HANDOFF
Updated: 2026-11-27T22:25:00Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: 44d3943 (M2-T8c task commit; this handoff is the follow-up)

## Where we are
Milestone: M2 - Parser   Task: M2-T8c - cargo-fuzz target   Status: done locally, committed; nightly smoke pending in CI
Next task: M2-T9 - criterion benchmark for a 10k-line document.

## What I just did (facts only)
- Added `fuzz/` as an independent workspace (own `[workspace]`, gitignored `Cargo.lock`, corpus/artifacts/target) with one `parse_document` libFuzzer target.
- The target rejects invalid UTF-8, then recursively asserts every AST/line/diagnostic span is ordered, in-bounds and on a UTF-8 boundary (D-037).
- Pinned `libfuzzer-sys = "=0.4.13"`; `arbitrary` is transitive and not declared directly. Added `NCSA` to `deny.toml` and `license = "MIT OR Apache-2.0"` to the fuzz package so `cargo deny --manifest-path fuzz/Cargo.toml check` passes.
- Type-checked the fuzz target by temporarily disabling `libfuzzer-sys`'s `link_libfuzzer` default feature; the manifest was restored and verified with `git diff --exit-code`.
- Updated `CHANGELOG.md`, `docs/QA.md`, `docs/ARCHITECTURE.md`, `docs/DECISIONS.md`, `docs/STATE.md` and `docs/TASKS.md`.

## Half-finished / uncommitted
- Only this handoff refresh and the `STATE.md` last-green-commit line.

## Next 3 steps (concrete, in order)
1. Commit this handoff refresh.
2. Start M2-T9: verify `criterion` version/license/maintenance, record a D-038 entry, and add a benchmark parsing a 10k-line `.http` document against the stated budget (<15 ms).
3. Close M2-GATE only after M2-T9, the CI fuzz smoke output, full verification on a clean tree, CHANGELOG/ARCHITECTURE/HANDOFF refresh and a local `m2-done` tag.

## Gotchas learned this session
- `libfuzzer-sys` build.rs compiles bundled C++ unless `link_libfuzzer` is disabled; this environment has no `c++`, so a normal `cargo check --manifest-path fuzz/Cargo.toml` fails in `cc-rs`.
- `cargo deny check --manifest-path ...` is invalid in cargo-deny 0.22.2; the path goes before `check`: `cargo deny --manifest-path fuzz/Cargo.toml check`.
- cargo-deny treats a path-only dependency as a wildcard: pin `version = "=0.1.0"` alongside `path`.
- `rustup`, nightly and `cargo-fuzz` are absent locally; only CI can run the 60-second smoke.

## Unverified / assumptions
- 60-second nightly fuzz smoke: not run locally (no nightly, cargo-fuzz or C++ compiler); CI `fuzz-smoke` job will execute it (M2-T8c; D-037).
- WASM build: local `wasm32-wasip2` target is unavailable (`E0463`, D-006); CI job exists.
- Zed dev-extension install and all UI behaviour: no Zed binary in this environment.
- GitHub Actions execution: workflows are YAML-verified only.

## Open questions for the human
- OQ-006: real repository URL (placeholder `https://github.com/example/restclientzed` remains in `extension.toml` and `CHANGELOG.md`).
- OQ-007: optional dedicated security contact for `docs/SECURITY.md`.

## State of the build
cargo check: pass  clippy: pass  fmt: pass  tests: workspace suite green (64 unit + 3 snapshot + 2 proptest + 1 boundary tests)  wasm build: fail locally (target missing)  deny: pass (root and fuzz workspace)  audit: pass  fuzz smoke: not run locally
