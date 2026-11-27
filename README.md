# REST Client for Zed

Write `.http` / `.rest` files, send requests from the editor, and inspect responses. Everything is Rust: a small WASM extension registers language support, a native language server provides editor features, and shared libraries implement parsing, variables and HTTP execution.

Inspired by [Huachao/vscode-restclient](https://github.com/Huachao/vscode-restclient). This project is written from its documented behaviour and does not copy its source code.

## Status

Milestone **M0** (workspace scaffold and verified Zed facts). Feature work starts at M1. See [`docs/TASKS.md`](docs/TASKS.md) for the checklist and [`docs/STATE.md`](docs/STATE.md) for current status.

## Repository layout

- `src/lib.rs`, `extension.toml` — Zed WASM extension (language registration + LSP lookup)
- `languages/` — tree-sitter grammars and editor queries (M1)
- `crates/restclient-syntax` — pure `.http` parser, AST, spans, diagnostics (M2)
- `crates/restclient-core` — pure variables, environments, response store (M3)
- `crates/restclient-http` — transport trait, native HTTP engine (M4)
- `crates/restclient-lsp` — native language server (M5+)
- `crates/restclient-cli` — `restclient` CLI used by Zed tasks and CI (M4+)
- `docs/` — architecture, decisions, settings, security and QA notes

## Install for development

1. Install the language server on your `PATH`:

   ```sh
   cargo install --path crates/restclient-lsp
   ```

2. In Zed, open the Extensions view, choose **Install Dev Extension**, and select this repository directory.
3. The extension currently requires `restclient-lsp` on `PATH`; automatic download with checksum verification arrives in M7.

## Zed settings

```jsonc
{
  // "on" shows code lenses above requests; "menu" puts them in the code action menu.
  "code_lens": "on",
  "lsp": {
    "restclient-lsp": {
      "settings": {
        "presentation": "document",
        "environments": {
          "$shared": { "version": "v1" },
          "dev": { "host": "http://localhost:8080" }
        },
        "activeEnvironment": "dev"
      }
    }
  },
  "file_types": { "HTTP (REST Client)": ["http", "rest"] }
}
```

The language name is `HTTP (REST Client)` to avoid colliding with the already-published `http` extension.

## `.zed/tasks.json` fallback

Works even with code lenses disabled:

```json
[
  {
    "label": "REST: Send request",
    "command": "restclient",
    "args": ["send", "$ZED_FILE", "--line", "$ZED_ROW"],
    "tags": ["http-request"],
    "reveal": "always"
  },
  {
    "label": "REST: Send all",
    "command": "restclient",
    "args": ["send", "$ZED_FILE", "--all"],
    "reveal": "always"
  }
]
```

Bind a key to `task::Spawn` if you want a shortcut for "REST: Send request".

## Known limitations

- Zed extensions have no webview or custom panel. Responses are opened as `.httpresp` documents; a terminal fallback uses the CLI.
- `@prompt` variables cannot collect free-form text in Zed; use environment-provided values or CLI stdin.
- "Copy as cURL" opens a scratch document containing the command; direct clipboard access is not exposed to Zed extensions.
- Until M7, the extension does not download the language server automatically.

Current documentation: [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) and [`docs/DECISIONS.md`](docs/DECISIONS.md). `SYNTAX.md`, `SETTINGS.md` and `SECURITY.md` are written with the features they document.

## License

Licensed under either of [Apache License 2.0](LICENSE-APACHE) or [MIT](LICENSE-MIT), at your option.
