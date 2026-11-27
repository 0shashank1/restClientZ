# HANDOFF
Updated: 2026-11-27T20:45:00Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: 61977e6 (M1-T7b task commit; this handoff is the follow-up)

## Where we are
Milestone: M2 - Parser   Task: M1-T7b - cross-parser request boundaries   Status: done, committed
Next task: M2-T8 - insta snapshots, proptest invariants and cargo-fuzz target.

## What I just did (facts only)
- Captured `@run` rows from `languages/http/runnables.scm` with tree-sitter-cli 0.25.10 and the pinned `rest-nvim/tree-sitter-http` grammar into `tests/fixtures/http/parser-boundaries.txt` (D-033).
- Added `crates/restclient-syntax/tests/request_boundaries.rs`; it compares the golden rows with both `split_blocks` and `parse_document_with_diagnostics` request spans and requires no diagnostics on both fixtures.
- The golden rows were diffed against live tree-sitter query output: `queries.http 0 8 17 25 28`, `variables.http 0`.
- Updated `docs/QA.md` §7 with regeneration commands, plus `docs/DECISIONS.md` (D-033), `docs/TASKS.md`, `docs/STATE.md`, `docs/ARCHITECTURE.md` and `CHANGELOG.md`.

## Half-finished / uncommitted
- None, tree clean.

## Next 3 steps (concrete, in order)
1. Start M2-T8: add `insta` snapshots for fixture ASTs/diagnostics, `proptest` invariants (no panic, in-bounds spans) and a `cargo-fuzz` target; record dependency/license justification in DECISIONS.md before adding crates.
2. Then M2-T9 (criterion benchmark).
3. Close M2-GATE only after snapshots, fuzz smoke, benchmark and full verification are recorded.

## Gotchas learned this session
- `tree-sitter query` must run from the pinned grammar checkout (or have parser directories configured); from another cwd it silently produced no rows in this check.
- Query output has two captures per `###` match; use only `capture: 0 - run` rows for boundary comparison.
- `LineIndex::byte_to_position(...).line` gives the shared row mapping without hand-counting newlines.
- fmt/clippy binaries are not on the default PATH: prepend `/tmp/opencode/rust-tools/usr/bin`.

## Unverified / assumptions
- WASM build: local `wasm32-wasip2` target is unavailable (`E0463`, D-006); CI job exists.
- `cargo audit`: advisory DB fetch timed out locally; CI workflow exists.
- Zed dev-extension install and all UI behaviour: no Zed binary in this environment.
- Golden rows reflect the pinned grammar rev and `runnables.scm`; regenerate if either changes.

## Open questions for the human
- OQ-006: real repository URL (placeholder `https://github.com/example/restclientzed` remains in `extension.toml` and `CHANGELOG.md`).
- OQ-007: optional dedicated security contact for `docs/SECURITY.md`.

## State of the build
cargo check: pass  clippy: pass  fmt: pass  tests: workspace suite green, including 64 syntax unit tests and 1 boundary integration test  wasm build: fail locally (target missing)  deny: pass  audit: unverified locally
