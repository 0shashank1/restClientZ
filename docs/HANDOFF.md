# HANDOFF
Updated: 2026-11-27T16:42:34Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: DOC-1 (`git log -1`)

## Where we are
Milestone: M0 complete (tag `m0-done`), then user-requested documentation   Task: DOC-1 - Complete user documentation   Status: done

## What I just did (facts only)
- Read the full `prompt.md` and wrote the missing documentation set: `docs/SYNTAX.md`, `docs/SETTINGS.md`, `docs/SECURITY.md`, `docs/QA.md`, and replaced the README skeleton with a complete step-by-step usage guide.
- Each document states its status explicitly (P0/P1/P2 and milestone availability) so specified behaviour is not presented as implemented.
- `docs/SYNTAX.md` covers `###` blocks, comments/directives, request lines, all body forms, file includes, file/env/request/system variables, auth, GraphQL, cURL, diagnostics and a "Differences from VS Code REST Client" table.
- `docs/SETTINGS.md` lists every LSP setting with type/default/status, environment precedence, per-request overrides, tasks.json and keybindings.
- `docs/SECURITY.md` records the threat model, mandatory redaction, file-inclusion confinement, TLS/host safety, storage permissions, supply-chain controls and private vulnerability reporting.
- Verified Zed task and keymap syntax from `https://zed.dev/docs/tasks.md` and `https://zed.dev/docs/key-bindings.md`; recorded as D-015. Added OQ-007 for a dedicated security contact.
- Added DOC-1 to `docs/TASKS.md`, refreshed `docs/STATE.md`, `docs/HANDOFF.md` and `CHANGELOG.md`.

## Half-finished / uncommitted
- None after the DOC-1 commit; the tree is clean.

## Next 3 steps (concrete, in order)
1. Start M1-T1: add `[grammars.http]` to `extension.toml` pinning `rest-nvim/tree-sitter-http` at `e061995f0caf2fa30f68fa1fdf2c08bcbd4629a8` (D-012).
2. M1-T2/T3: create `languages/http/config.toml` with `name = "HTTP (REST Client)"` and write `highlights.scm` + `outline.scm` against the grammar's node names.
3. M1-T4: write `runnables.scm` with a `@run` capture and tag `http-request`; keep the task/keybinding examples in sync with D-015.

## Gotchas learned this session
- Zed docs live at `/docs/<page>.md`; `keymaps.md` and `development-guide.md` are 404, the correct pages are `key-bindings.md` and `extensions/developing-extensions.md`.
- `code_lens` is a string (`off|on|menu`), not a boolean (D-003).
- Task keybindings require an argument object: `["task::Spawn", { "task_name": "..." }]`; a bare string only opens the picker.
- `cargo test --workspace --doc` warns about cdylib doc tests — benign.

## Unverified / assumptions
- WASM build, Zed dev-extension install/UI behaviour, GitHub Actions execution and `cargo audit` fetch remain unverified locally.
- Documented settings describe the target product; the M0 binaries are stubs and do not read them yet.
- Placeholder repository URL (OQ-006) and security contact (OQ-007) need human input before publishing.

## Open questions for the human
- Provide the real repository URL and, if desired, a dedicated security contact. Neither blocks M1.

## State of the build
cargo check: pass  clippy: pass  fmt: pass  tests: 0 passed/0 failed (six targets)  wasm build: fail locally (target missing)  deny: pass (2 duplicate warnings)  audit: unverified locally
