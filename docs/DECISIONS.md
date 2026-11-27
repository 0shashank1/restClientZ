# DECISIONS (append-only)

Format: `## D-NNN <title> (YYYY-MM-DD, by <agent>)` with Context / Decision / Alternatives / Consequences / Status.
Prefix verified external facts with `Verified (YYYY-MM-DD):` and include the evidence URL or command output.

## D-001 Pin zed_extension_api 0.7.0 and workspace dependencies (2026-11-27, by OpenCode Agent)
Context: M0-T2 needs reproducible versions; the WASM extension must use the current published Zed API.
Decision: Pin `zed_extension_api = "=0.7.0"`, `serde = "=1.0.229"`, `serde_json = "=1.0.154"`, `thiserror = "=2.0.21"`, `anyhow = "=1.0.105"`, `tokio = "=1.54.1"`, `tokio-util = "=0.7.20"`, `tracing = "=0.1.44"`, `tracing-subscriber = "=0.3.23"`, `tower-lsp-server = "=0.23.0"` in `[workspace.dependencies]`.
Alternatives: floating semver ranges (rejected: not reproducible); no shared versions (rejected: drift between crates).
Consequences: Later milestones must use these pins or record a new decision. All are permissively licensed (MIT and/or Apache-2.0) per crates.io API on 2026-11-27.
Verified (2026-11-27): `https://docs.rs/crate/zed_extension_api/latest` reports 0.7.0 (Apache-2.0, published 2025-09-12) and documents `Extension::new`, `language_server_command`, `language_server_workspace_configuration`, and `register_extension!`. Crate versions/licenses checked with `https://crates.io/api/v1/crates/<name>` using a User-Agent.
Status: accepted.

## D-002 MSRV and pinned toolchain (2026-11-27, by OpenCode Agent)
Context: prompt.md §7 asks for a pinned stable toolchain and a tested MSRV.
Decision: `rust-toolchain.toml` pins 1.100.0 with `rustfmt`, `clippy` and `wasm32-wasip2` target; workspace `rust-version = "1.88"`, `clippy.toml msrv = "1.88"`.
Alternatives: MSRV 1.85 (too low for planned sha2/cookie_store/time 1.88) — rejected.
Consequences: CI MSRV job must use 1.88. Local environment has rustc 1.100.0 but no rustup/rustfmt/clippy/wasm target.
Status: accepted.

## D-003 Verified Zed fact: code lens setting (2026-11-27, by OpenCode Agent)
Context: prompt.md §1 assumed `"code_lens": true`; prompt.md §13 Q2 asks for the exact key/value.
Decision: Use `"code_lens": "on"` in documented Zed settings; keep runnables and code actions as fallbacks for users with `"off"`.
Alternatives: boolean `true` (rejected: not valid).
Consequences: README/SETTINGS.md must show the string value.
Verified (2026-11-27): `https://zed.dev/docs/configuring-zed.md` lines 754-769: setting `code_lens`, default `off`, options `off`, `on`, `menu`, example `"code_lens": "on"`.
Status: accepted (contradicts prompt.md §8 example; reality wins).
