# STATE (keep under 60 lines; overwrite fields, don't append history)
Last updated: 2026-11-27T15:23:12Z by OpenCode Agent
Current milestone: M0 - Scaffold & verified facts
Current task: M0-T2 - Cargo workspace + toolchain + lints
Last green commit: none (repository just initialized)
Baseline: red (no Cargo workspace yet; see Blockers)

## Current task plan
- M0-T1: create docs state files and CLI mirror pointers. [done]
- M0-T2: create workspace Cargo.toml, toolchain, rustfmt/clippy configs, then verify.
- M0-T3: create the five library/binary crate stubs and verify.
- M0-T4: create extension.toml and WASM extension stub and verify.
- M0-T5: create deny.toml, licenses, README skeleton, .gitignore and verify.
- M0-T6: create CI skeleton and verify locally where possible.
- M0-T7: verify the six Zed API questions and record findings.
- M0-GATE: tick gate with evidence.

## Last verification
- `git init -b main` → initialized on `main`.
- `rustc --version` → rustc 1.100.0; `cargo --version` → cargo 1.100.0.
- `rustup` → not installed; `wasm32-wasip2` target not installed (sysroot has only x86_64-unknown-linux-gnu). WASM build cannot be verified in this environment.
- `curl https://docs.rs/zed_extension_api/latest/...` → HTTP 200; `curl https://zed.dev/docs/extensions/` → HTTP 308 redirect (docs reachable).

## Blockers
- rustup and the wasm32-wasip2 target are unavailable locally; M0-T4/M0-GATE WASM build must be marked unverified or installed if possible.
- cargo-deny, cargo-audit, cargo-fuzz, cargo-nextest and gh are not installed locally.

## Unverified
- All Zed platform facts in prompt.md §1 and §13 are still to be checked against current docs (M0-T7).
- No crate versions have been pinned yet.
