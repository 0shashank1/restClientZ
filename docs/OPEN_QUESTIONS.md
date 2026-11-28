# OPEN QUESTIONS

Unresolved items needing human input or an experiment. Strike through (keep visible) when resolved.

## ~~OQ-001 Toolchain availability (2026-11-27)~~ RESOLVED 2026-11-27
`rustup`/`wasm32-wasip2` are unavailable here. Accepted an explicit "unverified" note (D-006) and added a CI wasm job; no human action needed to continue. Rustfmt and clippy were recovered from local Fedora RPMs without a system install.

## ~~OQ-002 Language name collision (prompt.md §13 Q6)~~ RESOLVED 2026-11-27
The published `http` extension uses language name `http`; use `HTTP (REST Client)` for ours. See DECISIONS.md#D-004.

## ~~OQ-003 Code lens key and third-party executeCommand arguments (prompt.md §13 Q2)~~ RESOLVED 2026-11-27
`code_lens` is `off|on|menu`; commands must be listed in `execute_command_provider.commands` and arguments are forwarded. See DECISIONS.md#D-003 and D-009.

## ~~OQ-004 Clipboard support (prompt.md §13 Q4)~~ RESOLVED 2026-11-27
No clipboard API is exposed to Zed extensions. "Copy as cURL" will open a scratch document via `window/showDocument`; the CLI prints to stdout. See DECISIONS.md#D-011. Revisit only if a headless-safe clipboard path is required.

## ~~OQ-005 Prompt variables (prompt.md §13 Q3)~~ RESOLVED 2026-11-27
Zed renders `window/showMessageRequest` as a modal with action buttons and no text field (`crates/ui_prompt/src/ui_prompt.rs`). Implement `@prompt` via env-provided values and CLI stdin; document the limitation.

## OQ-006 Real repository URL (needed before publishing, M7)
`extension.toml` and `CHANGELOG.md` currently use the placeholder `https://github.com/example/restclientzed` because this repository has no remote. Replace it with the actual repository URL before publishing to the Zed extension registry. M7-T4 also passes the matching placeholder `example/restclientzed` to `latest_github_release`, so automatic download cannot succeed until this is resolved; `binary.path`/PATH overrides still work.

## OQ-007 Security contact (needed before publishing)
`docs/SECURITY.md` currently directs private reports through the repository host's vulnerability-reporting flow. Provide a dedicated security email or reporting URL if a different channel is required.
