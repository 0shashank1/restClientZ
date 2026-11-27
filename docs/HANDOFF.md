# HANDOFF
Updated: 2026-11-27T16:11:07Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: M0-GATE (`git log -1`)

## Where we are
Milestone: M0 - Scaffold & verified facts   Task: M0-GATE - Confirm gate   Status: done (tag `m0-done`)

## What I just did (facts only)
- Committed M0-T1..M0-T7 individually (`a1c475a` → `19d01fb`); the workspace, five crate stubs, Zed WASM extension, licenses, deny config, README, CI and verified Zed facts are all in `main`.
- Recovered rustfmt/clippy from Fedora RPMs into `/tmp/opencode/rust-tools` and cargo-deny/cargo-audit release binaries into `/tmp/opencode/`; no system-wide install was made.
- Fixed the workspace lint priority error (`rust_2018_idioms` now `priority = -1`) and ran `cargo fmt`, which reordered two imports in `src/lib.rs`.
- Ran the full local suite: `cargo check`, `fmt --check`, `clippy -D warnings`, `test`, `doc`, `doc-test` and `deny check` all pass. `cargo deny check` reports only two duplicate-version warnings (hashbrown, syn).
- `cargo audit` could not fetch the advisory database (git pack/timeout); `wasm32-wasip2` target is absent (`E0463`). Both are recorded as environment limitations, with CI jobs to cover them.
- Refreshed `CHANGELOG.md`, `docs/ARCHITECTURE.md`, `docs/STATE.md` and this handoff; added D-014 (no `license` key in `extension.toml`) and OQ-006 (placeholder repository URL).

## Half-finished / uncommitted
- None after the M0-GATE commit; the tree is clean.

## Next 3 steps (concrete, in order)
1. Start M1-T1: add `[grammars.http]` to `extension.toml` pinning `rest-nvim/tree-sitter-http` at `e061995f0caf2fa30f68fa1fdf2c08bcbd4629a8` (already decided in D-012).
2. M1-T2/T3: create `languages/http/config.toml` with `name = "HTTP (REST Client)"` and write `highlights.scm` + `outline.scm`; verify against the grammar's node names.
3. M1-T4: write `runnables.scm` emitting a `@run` capture and tag `http-request`, then document `$ZED_FILE`/`$ZED_ROW` task usage in README.

## Gotchas learned this session
- `rustup` is absent; fmt/clippy/deny/audit binaries were downloaded and extracted manually. Prepend `/tmp/opencode/rust-tools/usr/bin` to PATH for fmt/clippy.
- Workspace lint groups need an explicit lower `priority` than individual lints, or clippy reports `lint group ... has the same priority (0) as a lint`.
- `zed::register_extension!` generates undocumented functions; a crate-level `#![allow(missing_docs)]` is required with our workspace lints.
- `cargo test --workspace --doc` warns "doc tests are not supported for crate type(s) `cdylib`" — benign, not a failure.

## Unverified / assumptions
- `wasm32-wasip2` build, Zed dev-extension installation, GUI behaviour and GitHub Actions execution cannot be verified in this environment.
- `cargo audit` advisory-fetch failed locally; CI/audit workflow will retry.
- Placeholder repository URL (`https://github.com/example/restclientzed`) must be replaced before publishing (OQ-006).

## Open questions for the human
- Provide the real repository URL when it exists (OQ-006). No blocking decisions for M1.

## State of the build
cargo check: pass  clippy: pass  fmt: pass  tests: 0 passed/0 failed (six targets)  wasm build: fail locally (target missing)  deny: pass (2 duplicate warnings)  audit: unverified locally
