# HANDOFF
Updated: 2026-11-28T05:40:00Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: current HEAD (M3-GATE)

## Where we are
Milestone: M3 - Core variables/environments/request variables   Task: M3-GATE - Milestone gate   Status: done
M0/M1/M2/M3 gates are closed with local tags `m0-done`, `m1-done`, `m2-done`, `m3-done`; no publishing was performed.

## What I just did (facts only)
- Confirmed all M3 tasks T1-T7 were ticked and that `restclient-core` has no unsafe code, debug prints or TODOs.
- Cloned `078018c` into `/tmp/opencode/restclientzed-m3-gate` and ran the full verification suite from a clean checkout: check, fmt, clippy, workspace tests, doc-tests, docs, root + fuzz deny and audit all passed.
- Ticked M3-GATE in `docs/TASKS.md` with the clean-clone output summary, added `Verified in M3` to `CHANGELOG.md`, and updated `docs/ARCHITECTURE.md` to reflect M3 completion.
- Refreshed `docs/STATE.md` and this handoff; created the local `m3-done` tag on the gate commit.

## Half-finished / uncommitted
- None; tree is clean at the M3-GATE commit.

## Next 3 steps (concrete, in order)
1. Start M4-TN: expand M4 from `prompt.md` §11 into checklist tasks in `docs/TASKS.md` and commit as `docs(tasks): expand M4` before touching implementation code.
2. Pick the first unchecked M4 task, read its acceptance criteria and the relevant `prompt.md` section, then write tests before code.
3. Keep all HTTP behind `Transport` in `restclient-http`, keep core pure, and commit one task at a time with full verification.

## Gotchas learned this session
- A fresh clone has no `fuzz/Cargo.lock` because it is intentionally untracked; run `cargo metadata --manifest-path fuzz/Cargo.toml --format-version 1` before the fuzz `deny check`.
- The clean-clone gate intentionally uses the source commit before the docs-only gate commit; the gate commit is current HEAD and tagged `m3-done`.
- Root `cargo deny check` alone did not catch the `encoding_rs` license; always run the fuzz lockfile check too.
- Nightly fuzz, WASM and Zed UI checks cannot be verified locally; record them as CI-only rather than green.

## Unverified / assumptions
- 60-second nightly fuzz smoke for both targets: no nightly, cargo-fuzz or C++ toolchain locally; CI `fuzz-smoke` job exists.
- WASM build: local `wasm32-wasip2` target missing (`E0463`, D-006); CI job exists.
- Zed dev-extension install and all UI behaviour: no Zed binary in this environment.
- GitHub Actions execution: workflows are YAML-verified only.

## Open questions for the human
- OQ-006: real repository URL (placeholder `https://github.com/example/restclientzed` remains in `extension.toml` and `CHANGELOG.md`) — must be resolved before any publishing.
- OQ-007: optional dedicated security contact for `docs/SECURITY.md`.

## State of the build
cargo check: pass  clippy: pass  fmt: pass  tests: workspace suite green (54 core unit + 4 core proptest + 64 syntax + 3 snapshot + 2 syntax proptest + 1 boundary)  wasm build: fail locally (target missing)  deny: pass (root and fuzz, clean clone)  audit: pass  fuzz smoke: CI only  benchmarks: 434 µs / 4.38 ms
