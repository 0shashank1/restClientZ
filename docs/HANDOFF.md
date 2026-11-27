# HANDOFF
Updated: 2026-11-27T21:15:00Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: a334b2b (M2-T8a task commit; this handoff is the follow-up)

## Where we are
Milestone: M2 - Parser   Task: M2-T8a - fixture AST/diagnostic snapshots   Status: done, committed
Next task: M2-T8b - proptest invariants (no panics, in-bounds UTF-8 spans).

## What I just did (facts only)
- M2-T7 (`186cd1e`), M1-T7b (`61977e6`) and the M2-T8 split (`f2d4ea3`) are committed before M2-T8a.
- Added `insta = "=1.49.0"` (dev-only, default features off) with dependency justification in D-034; `deny.toml` already allowed Apache-2.0.
- Added `crates/restclient-syntax/tests/fixture_snapshots.rs` and three `.snap` files covering `queries.http`, `variables.http` and a new invalid `diagnostics.http`.
- Snapshot review revealed diagnostics are grouped by check rather than strict source order; rustdoc and D-035 now say callers should sort by `Diagnostic::span`.
- `cargo audit` now succeeds locally (1571 advisories, 106 locked crates); this is no longer an unverified item.
- Updated `CHANGELOG.md`, `docs/QA.md`, `docs/ARCHITECTURE.md`, `docs/DECISIONS.md`, `docs/STATE.md` and `docs/TASKS.md`.

## Half-finished / uncommitted
- Only this handoff update and the `STATE.md` last-green-commit line.

## Next 3 steps (concrete, in order)
1. Commit this handoff refresh.
2. Start M2-T8b: add `proptest` as a dev-dependency (verify version/license/maintenance and record in DECISIONS.md), then property-test parser no-panic, span bounds and UTF-8 boundaries across generated inputs.
3. Then M2-T8c (cargo-fuzz target and 60-second smoke run) and M2-T9 (criterion benchmark). Close M2-GATE only after all evidence is recorded.

## Gotchas learned this session
- `insta` writes `.snap.new` and fails by default; `INSTA_UPDATE=always cargo test -p restclient-syntax --test fixture_snapshots` generates snapshots, but they must be reviewed before committing.
- An `insta` snapshot exposed that M2-T7 diagnostics are grouped by check, not source-sorted; no behaviour change was needed.
- `cargo audit` works with `/tmp/opencode/cargo-audit/.../cargo-audit` now that the advisory DB is cached.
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
cargo check: pass  clippy: pass  fmt: pass  tests: workspace suite green (64 unit + 3 snapshot + 1 boundary tests)  wasm build: fail locally (target missing)  deny: pass  audit: pass
