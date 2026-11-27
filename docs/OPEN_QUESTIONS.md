# OPEN QUESTIONS

Unresolved items needing human input or an experiment. Strike through (keep visible) when resolved.

## OQ-001 Toolchain availability (2026-11-27)
`rustup` is not installed and only `x86_64-unknown-linux-gnu` is present. The required `cargo build --release --target wasm32-wasip2` check cannot run locally. Can the human install rustup + the target, or accept an explicit "unverified" note for the WASM gate? No decision needed to continue scaffolding.

## ~~OQ-002 Language name collision (prompt.md §13 Q6)~~ RESOLVED 2026-11-27
The published `http` extension uses language name `http`; use `HTTP (REST Client)` for ours. See DECISIONS.md#D-004.

## ~~OQ-003 Code lens key and third-party executeCommand arguments (prompt.md §13 Q2)~~ RESOLVED 2026-11-27
`code_lens` is `off|on|menu`; commands must be listed in `execute_command_provider.commands` and arguments are forwarded. See DECISIONS.md#D-003 and D-009.

## OQ-004 Clipboard support (prompt.md §13 Q4)
`window/showMessageRequest` was verified to offer buttons only (no text input), so `@prompt` must use env/CLI values. Clipboard copy for "Copy as cURL" remains unresolved; the current plan is a scratch `.httpresp`-style document via `window/showDocument` or a message containing the command. Decide in M6.

## OQ-005 Prompt variables (prompt.md §13 Q3) RESOLVED 2026-11-27
Zed renders `window/showMessageRequest` as a modal with action buttons and no text field (`crates/ui_prompt/src/ui_prompt.rs`). Implement `@prompt` via env-provided values and CLI stdin; document the limitation.
