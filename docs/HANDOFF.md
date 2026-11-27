# HANDOFF
Updated: 2026-11-27T21:45:00Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: 8c9e849 (M2-T8b task commit; this handoff is the follow-up)

## Where we are
Milestone: M2 - Parser   Task: M2-T8b - proptest invariants   Status: done, committed
Next task: M2-T8c - cargo-fuzz target and 60-second smoke run.

## What I just did (facts only)
- M2-T8a snapshots are committed at `a334b2b`; the M2-T8 split is at `f2d4ea3`.
- Added `proptest = "=1.12.0"` (dev-only, `default-features = false`, `features = ["std"]`) with dependency justification in D-036.
- Added `crates/restclient-syntax/tests/parser_properties.rs`: two 256-case properties over syntax-like atoms and arbitrary Unicode strings recursively validate all AST, line and diagnostic spans.
- Updated `CHANGELOG.md`, `docs/QA.md`, `docs/ARCHITECTURE.md`, `docs/DECISIONS.md`, `docs/STATE.md` and `docs/TASKS.md`.
- `cargo audit` passes locally with 117 locked crates; deny remains green.

## Half-finished / uncommitted
- Only this handoff refresh and the `STATE.md` last-green-commit line.

## Next 3 steps (concrete, in order)
1. Commit this handoff refresh.
2. Start M2-T8c: create a `fuzz/` crate with a parser target, add `libfuzzer-sys` and `arbitrary` with license/version justification in DECISIONS.md, and smoke-run it for 60 seconds if nightly is available; otherwise record it as unverified locally.
3. Then M2-T9 (criterion benchmark) and M2-GATE. Close M2-GATE only after snapshots, fuzz smoke, benchmark and full verification are recorded.

## Gotchas learned this session
- `proptest!` is exported at `proptest::proptest`, not in the prelude; import the macro explicitly.
- Clippy rejects a `match` with one meaningful arm plus `_`; use `if let` for non-exhaustive external enums.
- `Part` stores `Spanned<Body>`; validate both `part.body.span` and `part.body.value`.
- fmt/clippy binaries are not on the default PATH: prepend `/tmp/opencode/rust-tools/usr/bin`.

## Unverified / assumptions
- WASM build: local `wasm32-wasip2` target is unavailable (`E0463`, D-006); CI job exists.
- Zed dev-extension install and all UI behaviour: no Zed binary in this environment.
- Nightly fuzz smoke (M2-T8c) has not run yet.
- Golden tree-sitter boundary rows must be regenerated if the grammar rev or `runnables.scm` changes.

## Open questions for the human
- OQ-006: real repository URL (placeholder `https://github.com/example/restclientzed` remains in `extension.toml` and `CHANGELOG.md`).
- OQ-007: optional dedicated security contact for `docs/SECURITY.md`.

## State of the build
cargo check: pass  clippy: pass  fmt: pass  tests: workspace suite green (64 unit + 3 snapshot + 2 proptest + 1 boundary tests)  wasm build: fail locally (target missing)  deny: pass  audit: pass
