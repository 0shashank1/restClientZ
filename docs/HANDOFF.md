# HANDOFF
Updated: 2026-11-27T21:24:28Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: current HEAD (M4-T8)

## Where we are
Milestone: M4 - HTTP executor + CLI send   Task: M4-T8 - CLI command structure   Status: done
M0-M3 gates are closed with local tags; M4 tasks T0-T8 are ticked. Next step is M4-T9.

## What I just did (facts only)
- Replaced the CLI stub with four modules behind a thin `main.rs`: `cli.rs` (clap args + `ExitCode`), `settings.rs` (settings/env JSON/dotenv loading and merge), `runtime.rs` (system variables), `commands.rs` (send/curl/check/envs).
- Added `clap`, `serde_json`, `thiserror`, `tokio`, `tokio-util` and the three local crates to `crates/restclient-cli/Cargo.toml`; no new external versions beyond already pinned workspace deps.
- `send` supports `--line`, `--name`, `--all`, `--env`, `--format`, `--output`, `--no-color`, `--fail-on-http-error` and `--settings`. `--line` is 1-based so Zed `$ZED_ROW` passes through unchanged.
- `check` writes diagnostics to stderr and exits 3 on error-severity findings; `--fail-on-http-error` exits 4 on 4xx/5xx. Other failures exit 1, clap usage errors 2.
- Environments merge in `prompt.md` §5.2 order; dotenv values are shared; `--env` overrides `activeEnvironment`. Zed settings, bare settings objects and both env JSON shapes are accepted.
- Added 19 CLI unit tests; recorded D-053 and updated TASKS/STATE/ARCHITECTURE/CHANGELOG/SETTINGS/README.
- Full local verification is green; manual smoke against `python3 -m http.server` exercised all four commands, output files and exit codes 3/4.

## Half-finished / uncommitted
- None after the M4-T8 commit; the tree is clean.

## Next 3 steps (concrete, in order)
1. M4-T9: add automated CLI end-to-end tests with a local server (wiremock or `std::net`) covering `send --line/--name/--all/--format/--env/--output`, tasks.json-style argv and `check` exit status.
2. M4-GATE: full clean verification, CHANGELOG/ARCHITECTURE refresh, local `m4-done` tag.
3. Expand M5 tasks from `prompt.md` §11 in a `docs(tasks)` commit before starting M5.

## Gotchas learned this session
- Binary crates trigger `unreachable_pub`; use `pub(crate)` for all module items and let `main.rs` be the only public surface.
- `EnvironmentSet::insert` keys by `Environment::name()`; `merge_layers` returns an environment named `merged`, so merging via it would overwrite every named slot. Build the final `Environment::new(name)` directly with first-layer-wins insertion instead.
- Workspace clippy denies `panic!` even in tests unless the test module has `#[allow(clippy::panic)]`.
- `clippy::similar_names` flagged `prepared` next to `preparer`; use `ready` for the prepared send.
- A bare settings JSON object (`{"activeEnvironment": ...}`) is accepted as well as the full Zed `lsp.restclient-lsp.settings` nesting.

## Unverified / assumptions
- `allowExternalFiles` is documented but not wired; the preparer rejects all workspace escapes.
- Proxy/TLS behaviour was exercised only by local wiremock tests; no real proxy or remote TLS endpoint locally.
- 60-second nightly fuzz smoke, WASM build, Zed UI and GitHub Actions execution remain CI-only locally.

## Open questions for the human
- OQ-006: real repository URL (placeholder remains before publishing).
- OQ-007: optional dedicated security contact for `docs/SECURITY.md`.

## State of the build
cargo check: pass  clippy: pass  fmt: pass  tests: workspace suite green (19 CLI unit + 54 core unit + 4 core proptest + 35 http unit + 11 transport integration + 5 format integration + 3 curl integration + 64 syntax + 3 snapshot + 2 syntax proptest + 1 boundary)  wasm build: fail locally (target missing)  deny: pass (root + fuzz)  audit: pass (271 locked crates)  fuzz smoke: CI only
