# STATE (keep under 60 lines; overwrite fields, don't append history)
Last updated: 2026-11-27T16:05:00Z by OpenCode Agent
Current milestone: M0 - Scaffold & verified facts
Current task: M0-GATE - confirm milestone gate
Last green commit: c025d08 (M0-T6; M0-T7 changes are uncommitted)
Baseline: green for available checks (cargo check/test); fmt/clippy unavailable locally

## Current task plan
- M0-T1: create docs state files and CLI mirror pointers. [done, committed a1c475a]
- M0-T2: workspace manifest, toolchain, rustfmt/clippy configs, shared lints and pinned deps. [done, uncommitted]
- M0-T3: create the five library/binary crate stubs and verify. [done, uncommitted]
- M0-T4: create extension.toml and WASM extension stub implementing zed::Extension. [done, uncommitted]
- M0-T5: deny.toml, licenses, README skeleton, .gitignore. [done, uncommitted]
- M0-T6: CI skeleton. [done, uncommitted]
- M0-T7: record verified Zed API facts (research already done; write-up pending). [done, uncommitted]
- M0-GATE: tick with evidence. [in progress]

## Last verification
- `cargo check --workspace --all-targets` → Finished clean (no warnings after lint config).
- `cargo test --workspace` → 0 tests, 0 failed (all six targets).
- `cargo doc --workspace --no-deps` → clean, no warnings.
- `cargo fmt --all -- --check` → NOT RUN: `cargo fmt` is unavailable (`no such command: fmt`; rustfmt component absent).
- `cargo clippy --workspace --all-targets -- -D warnings` → NOT RUN: cargo-clippy absent.
- WASM build → FAILED locally with `error[E0463]: can't find crate for core` (`wasm32-wasip2` target absent). Recorded in DECISIONS.md#D-006; CI must verify.

## Blockers
- rustfmt and clippy are not installed in this environment; cannot run required lint commands locally. CI will run them.
- rustup / wasm32-wasip2 target unavailable; WASM build cannot be verified locally.

## Unverified
- No Zed installation available; manual dev-extension install check deferred to the user.
- cargo-deny, cargo-audit, cargo-fuzz, gh not installed locally; `cargo deny --version` → `no such command: deny`.
- Cargo.lock was updated in M0-T3 but not staged in that commit; it is included with M0-T5 to restore a clean tree.

## Verified facts collected for M0-T7
- zed_extension_api 0.7.0 (docs.rs, Apache-2.0) with `Extension` trait signature and `register_extension!`.
- `code_lens` setting accepts "off" | "on" | "menu" (default "off"), not a boolean.
- Zed advertises and handles `window/showDocument`, including `takeFocus` and `selection`.
- LSP code lens commands execute via `workspace/executeCommand` only if listed in capabilities; arguments are forwarded.
- `window/showMessageRequest` renders action buttons only (no text input), so `@prompt` needs an env/CLI fallback.
- Existing published Zed extension `http` uses language name "http"; choose "HTTP (REST Client)" for ours.
