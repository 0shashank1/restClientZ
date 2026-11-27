# ARCHITECTURE (living document)

Derived from `prompt.md`. This file tracks the code as it exists, not only as planned.
Last updated: 2026-11-27T16:11:07Z (M0-GATE: scaffold complete).

## Planned crate graph

```text
crates/restclient-syntax  (pure: AST, spans, diagnostics, no I/O)
        ↓
crates/restclient-core    (pure: variables, environments, response store, redaction)
        ↓
crates/restclient-http    (async Transport impl, auth, cookies, TLS, proxy)
        ↓                 ↘
crates/restclient-lsp     crates/restclient-cli
(native binary, stdio)    (native binary, tasks.json fallback)

root package src/lib.rs   (WASM cdylib: language registration + LSP binary lookup/download)
```

## Invariants (see AGENTS.md §4)
1. Syntax and core are pure, `#![forbid(unsafe_code)]`, no I/O/async/network/filesystem.
2. All HTTP goes through the `Transport` trait in `restclient-http`.
3. The WASM extension contains no business logic and no heavy dependencies.
4. The LSP writes protocol to stdout only; logs go to stderr via `tracing`.
5. LSP positions are UTF-16 code units; internal spans are byte offsets.
6. The hand-written Rust parser is the semantic source of truth; tree-sitter is for editor syntax only.

## Current implementation status (M0 complete)
- Root package `restclient-ext` is a `cdylib`; `src/lib.rs` implements `zed::Extension::new` and `language_server_command`.
- `language_server_command` resolves `LspSettings::for_worktree(...).binary.path` → `worktree.which("restclient-lsp")` → error. Automatic download is M7.
- `extension.toml`: id `rest-client`, language server `restclient-lsp` bound to language `HTTP (REST Client)`. Grammar declaration is M1-T1.
- Five workspace crates exist as documented library/binary stubs; no parser/resolver/HTTP code yet.
- CI has jobs for lint, tests (3 OS), MSRV, wasm, docs, fuzz smoke and coverage; audit/deny run in a separate scheduled workflow.
- `deny.toml` allow-list covers the pinned dependency graph; `cargo deny check` passes locally.

## Response presentation (planned, prompt.md §4)
`document` (`.httpresp` + `window/showDocument`) → `message` → `terminal` (CLI via runnables). No webview is possible in Zed extensions.

## Verification of this document
Each milestone gate must confirm this file matches the code; differences must be fixed in the same commit.
