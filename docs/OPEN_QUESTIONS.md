# OPEN QUESTIONS

Unresolved items needing human input or an experiment. Strike through (keep visible) when resolved.

## OQ-001 Toolchain availability (2026-11-27)
`rustup` is not installed and only `x86_64-unknown-linux-gnu` is present. The required `cargo build --release --target wasm32-wasip2` check cannot run locally. Can the human install rustup + the target, or accept an explicit "unverified" note for the WASM gate? No decision needed to continue scaffolding.

## OQ-002 Language name collision (prompt.md §13 Q6)
Check whether an existing published Zed HTTP/REST extension already claims the language name `HTTP` or suffixes `http`/`rest`. Must be resolved in M1 before naming is finalised.

## OQ-003 Code lens key and third-party executeCommand arguments (prompt.md §13 Q2)
Must verify against current Zed docs during M0-T7. Not blocking M0 scaffold.

## OQ-004 Prompt/clipboard support (prompt.md §13 Q3/Q4)
Must verify against current Zed/LSP docs during M0-T7. Not blocking M0 scaffold.
