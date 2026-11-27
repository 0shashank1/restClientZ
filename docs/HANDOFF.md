# HANDOFF
Updated: 2026-11-28T04:30:00Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: current HEAD (M3-T5c)

## Where we are
Milestone: M3 - Core variables/environments/request variables   Task: M3-T5c - XPath extraction   Status: done
M0/M1/M2 gates are closed with local tags `m0-done`, `m1-done`, `m2-done`; M3 tasks T1-T5c are ticked in `docs/TASKS.md`.

## What I just did (facts only)
- Pinned `xmloxide = "=0.6.0"` with `default-features = false` in the workspace and `restclient-core` (D-045); rejected `sxd-xpath` because its last release was 2018.
- Added `BodySelector::XPath` to `crates/restclient-core/src/request_var.rs`: parse-time XPath validation, lazy evaluation from the document/root-element context, comma-joined node sets, XPath 1.0 scalar string conversion, secret-path masking and typed `InvalidPath` errors.
- Added four unit tests (attributes, element text, scalar functions, sensitivity/bad XML); `restclient-core` now has 48 passing tests.
- Updated `docs/TASKS.md`, `docs/STATE.md`, `docs/DECISIONS.md` (D-045), `docs/ARCHITECTURE.md`, `docs/SYNTAX.md`, `CHANGELOG.md` and this handoff.
- Full verification is green: check, fmt, clippy `-D warnings`, workspace tests, doc-tests, `cargo doc`, root + fuzz `cargo deny check`, `cargo audit` (165 locked crates).

## Half-finished / uncommitted
- None; tree is clean at the M3-T5c commit.

## Next 3 steps (concrete, in order)
1. If the session continues, start M3-T6: wire `Resolver` to system variables, environments and request variables with explicit precedence and a documented unresolved-variable policy (see `prompt.md` §5.2 and `crates/restclient-core/src/resolver.rs`).
2. Add tests for precedence conflicts, masking and lazy `ResponseStore` lookups before changing resolver behavior.
3. Keep `restclient-core` pure (no I/O); environment/system data continues to arrive through injectable providers from the LSP/CLI.

## Gotchas learned this session
- `xmloxide`'s default feature is `cli` (pulls clap); always use `default-features = false` for library use.
- `XPathNode::Attribute` stores an owner node and an attribute *index*, not a name; fetch it with `Document::attributes(owner).get(index)`.
- Clippy's `doc_markdown` lint requires backticks around `JSONPath` and `XPath` in doc comments, including module docs.
- Invoke the extracted cargo-audit binary via `cargo audit` with its directory on PATH; running the binary directly prints cargo-style usage.

## Unverified / assumptions
- 60-second nightly fuzz smoke: no nightly, cargo-fuzz or C++ toolchain locally; CI `fuzz-smoke` job exists.
- WASM build: local `wasm32-wasip2` target missing (`E0463`, D-006); CI job exists.
- Zed dev-extension install and all UI behaviour: no Zed binary in this environment.
- GitHub Actions execution: workflows are YAML-verified only.

## Open questions for the human
- OQ-006: real repository URL (placeholder `https://github.com/example/restclientzed` remains in `extension.toml` and `CHANGELOG.md`) — must be resolved before any publishing.
- OQ-007: optional dedicated security contact for `docs/SECURITY.md`.

## State of the build
cargo check: pass  clippy: pass  fmt: pass  tests: workspace suite green (48 core + 64 syntax + 3 snapshot + 2 proptest + 1 boundary)  wasm build: fail locally (target missing)  deny: pass (root and fuzz)  audit: pass  fuzz smoke: CI only  benchmarks: 434 µs / 4.38 ms
