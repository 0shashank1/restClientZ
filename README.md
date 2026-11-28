# REST Client for Zed

Write `.http` / `.rest` files, send requests from the editor, and inspect responses — entirely in Rust. A small WASM extension registers the language with Zed; a native language server provides editor features and executes requests; shared crates implement parsing, variables and HTTP.

Inspired by [Huachao/vscode-restclient](https://github.com/Huachao/vscode-restclient). This project is written from documented behaviour and does not copy its source code.

> **Status: milestone M8 — editor completion/navigation/code actions.** The parser, HTTP executor, LSP execution features, CLI and automatic checksum-verified language-server download are complete (M7 tagged `m7-done`); completion for methods, headers/values and `{{...}}` variables and request paths, masked hover, definition/references/rename for file variables and `@name` requests, code actions, and deferred environment-switch/cookie/history commands are available. The "Available in" column tells you which milestone unlocked each step. Progress is tracked in [`docs/TASKS.md`](docs/TASKS.md) and [`docs/STATE.md`](docs/STATE.md).

---

## Contents

| Document | What it covers |
|---|---|
| This README | Install, configure, send your first request, CLI, known limitations |
| [`docs/SYNTAX.md`](docs/SYNTAX.md) | Complete request syntax, variables, directives, auth, differences from VS Code REST Client |
| [`docs/SETTINGS.md`](docs/SETTINGS.md) | Every user-visible setting with defaults, tasks and keybindings |
| [`docs/SECURITY.md`](docs/SECURITY.md) | Threat model, redaction, file inclusion, TLS, vulnerability reporting |
| [`docs/QA.md`](docs/QA.md) | Manual QA checklist for macOS, Linux and Windows |
| [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) | How the three tiers divide work |
| [`docs/DECISIONS.md`](docs/DECISIONS.md) | Verified Zed API facts and design decisions |
| [`CHANGELOG.md`](CHANGELOG.md) | User-facing changes |

---

## Features at a glance

| Area | P0 (MVP) | P1 (v1.0) | P2 (later) |
|---|---|---|---|
| Syntax | `###` blocks, comments, request line with URL continuation, headers, raw/JSON/XML/form/multipart bodies, file includes, named requests | GraphQL, cURL import | — |
| Variables | File, environment, request (JSONPath/XPath), system variables, `\{{` escaping, cycle detection | Prompt variables via settings/env/CLI stdin | AAD/OIDC tokens |
| Auth | Basic (auto base64), Bearer pass-through | Digest, AWS SigV4, client certs, custom CA | OAuth/AAD |
| Responses | `.httpresp` documents, pretty-print, cookies, redirects, proxy, timeouts, size cap | Bounded redacted persistent request history | Assertions |
| Editor | Diagnostics, completion, document symbols, code lens, runnable ▶ | Hover, go-to-definition/references/rename, folding, code actions | Formatting, semantic tokens |
| CLI | `send`, `curl`, `check`, `envs` | — | — |

Priority definitions and the explicit non-goals (no webview, no pre-request scripts, no telemetry) are in `prompt.md` §3.

---

## Step-by-step

### 1. Install the language server (Available in: M7 automatic; manual override always available)

The extension resolves `restclient-lsp` in this order:

1. `lsp.restclient-lsp.settings.binary.path` — an explicit absolute path (works offline and bypasses the download).
2. `worktree.which("restclient-lsp")` — a binary already on your `PATH`.
3. A previously downloaded binary in the extension's work directory that carries the `.sha256-verified` marker.
4. The latest stable GitHub release asset matching your OS and CPU (`docs/DECISIONS.md#D-067`).

For step 4, Zed downloads the release's `SHA256SUMS` and the archive, verifies the archive's SHA-256 **before** extraction, extracts it, makes the binary executable and caches it with the marker. Progress is reported through Zed's language-server installation status; stale version directories are removed. Only `restclient-lsp` is resolved from the cache — the CLI is also shipped in the archive but must be installed separately if you want it:

```sh
cargo install --path crates/restclient-lsp   # restclient-lsp (manual alternative)
cargo install --path crates/restclient-cli   # restclient CLI
```

Automatic install needs network access on first use; later sessions reuse the verified cache.

### 2. Install the extension (Available in: M0)

1. Open Zed's Extensions view.
2. Choose **Install Dev Extension** and select this repository's root directory.
3. Reload Zed. The extension registers the language **`HTTP (REST Client)`** and the `restclient-lsp` language server.

The language is deliberately named `HTTP (REST Client)` rather than `HTTP` to avoid colliding with the already-published Zed `http` extension (`docs/DECISIONS.md#D-004`).

### 3. Configure Zed (Available in: M0/M1)

Add to your Zed `settings.json`:

```jsonc
{
  "code_lens": "on",                         // "off" | "on" | "menu" — a string, not a boolean
  "file_types": { "HTTP (REST Client)": ["http", "rest"] },
  "lsp": {
    "restclient-lsp": {
      "settings": {
        "followRedirect": true,
        "timeoutMs": 30000,
        "presentation": "document",
        "environments": {
          "$shared": { "version": "v1" },
          "dev": { "host": "http://localhost:8080", "token": "dev-token" },
          "prod": { "host": "https://api.example.com" }
        },
        "activeEnvironment": "dev"
      }
    }
  }
}
```

Keep `code_lens` off if you prefer the gutter ▶ runnable; it works with no LSP involvement. Every setting and default is documented in [`docs/SETTINGS.md`](docs/SETTINGS.md).

### 4. Write a request (Available in: M1 highlighting, M2 semantics)

Create `demo.http`:

```http
@host = http://localhost:8080
@version = v1

### login
# @name login
POST {{host}}/api/{{version}}/login
Content-Type: application/json

{"user":"dev","pass":"secret"}

### profile
GET {{host}}/api/{{version}}/profile
Authorization: Bearer {{login.response.body.$.token}}
```

See [`docs/SYNTAX.md`](docs/SYNTAX.md) for the full reference.

### 5. Send it (Available in: M4 CLI, M6 LSP)

Pick any of three paths:

- **Gutter ▶** — a runnable from `runnables.scm`; works even with code lenses disabled.
- **Code lens** — click `Send Request` above the request (needs `"code_lens": "on"` or `"menu"`).
- **Task fallback** — run `task: spawn` and choose `REST: Send request`, or bind a key (see `docs/SETTINGS.md` §6).

### 6. Read the response (Available in: M6)

With the default `presentation: "document"`, the response is written to `.restclient/responses/<name-or-line>-<timestamp>.httpresp` and opened in Zed:

```text
HTTP/1.1 200 OK
# duration: 123ms  size: 4.1KB  request: login
content-type: application/json

{ "token": "..." }
```

Saved documents are opened as `HTTP Response (REST Client)` files: the status line and headers are highlighted, and JSON/HTML/XML bodies are highlighted even when the server omits `Content-Type` (`docs/DECISIONS.md#D-024`). `message` shows a summary and path; `terminal` runs the CLI in Zed's terminal. Binary bodies are saved to a file, not dumped as text.

### 7. Switch environments (Available in: M5/M8)

Two in-editor ways, plus a setting:

1. Code action: **Switch environment → `<name>`**.
2. Command: `restclient.switchEnvironment` with `{"name": "staging"}`.
3. Set `activeEnvironment` in Zed settings.

`# @env <name>` is recognised by the parser but is not applied by the language server in this build; use one of the three paths above (`docs/DECISIONS.md#D-078`).

### 8. Use editor features (Available in: M8)

- **Completion** suggests HTTP methods, common headers/values, file variables, active-environment/`$shared` names, system variables and `{{login.response.body.$.token}}`-style request paths.
- **Hover** resolves variables with sensitive values masked, documents common headers and system variables, and previews named requests with redacted response bodies.
- **Go to definition / references / rename** work for file variables and `# @name` requests, with UTF-16-safe ranges for multibyte text.
- **Code actions** repeat the four request commands, offer environment switching by name, and extract a selected value into a file variable.
- **Commands** also include `restclient.clearCookies` and `restclient.clearHistory`; both return `{"cleared": true}` and carry no values.

These are LSP features: whether Zed displays completion, hover, navigation and code actions depends on which requests that Zed version surfaces. Diagnostics, document symbols, folding, code lenses and request execution are editor-visible independently.

### 9. Use the CLI (Available in: M4)

```sh
restclient send demo.http --line 7
restclient send demo.http --name login --env dev --format json
restclient send demo.http --all --output out/
restclient curl demo.http --line 7          # print as cURL
restclient check demo.http                  # CI-friendly: nonzero exit on errors
restclient envs                             # list environments
```

`check` is suitable for CI; `send --fail-on-http-error` exits nonzero on 4xx/5xx. Exit codes are `0` success, `1` runtime error, `2` bad arguments, `3` diagnostics, `4` HTTP error. `--line` is 1-based so Zed's `$ZED_ROW` can be passed through unchanged. Full option list in `docs/SETTINGS.md` §8.

---

## Security

Secrets are redacted from logs, default history and response files; file includes are confined to the workspace; TLS verification is on by default. Persistent history can store raw bodies, URLs and headers only with the explicit `allowUnredactedHistory: true` opt-in. Read [`docs/SECURITY.md`](docs/SECURITY.md) before storing credentials in settings or `.http` files, and for private vulnerability reporting instructions.

---

## Known limitations

- **No webview or custom panel.** Zed extensions cannot provide one, so responses are opened as `.httpresp` documents with `window/showDocument`, or shown as a message / terminal output (`docs/DECISIONS.md#D-008`).
- **`@prompt` cannot collect free-form text in Zed.** Provide values through the LSP's `prompts`/`publicPrompts` settings or `RESTCLIENT_PROMPT_<NAME>`, or through CLI `--prompt`/`--public-prompt` or piped `NAME=VALUE` stdin. Values are secret by default (`docs/DECISIONS.md#D-010`, D-080).
- **"Copy as cURL" opens a scratch document** rather than writing to the clipboard; the CLI prints to stdout (`docs/DECISIONS.md#D-011`).
- **No status-bar environment picker.** Use the `Switch environment → <name>` code action, the `restclient.switchEnvironment` command, a setting, or a directive (`prompt.md` §5.4).
- **Automatic install needs network access and a supported platform.** x86_64/aarch64 macOS, Linux (glibc) and Windows are published; 32-bit x86 and other platforms have no release asset, so install manually or use `binary.path`. Zed does not report a libc flavour, so Linux auto-install always selects the glibc archive; musl archives are published for manual use only. The `example/restclientzed` repository is still a placeholder (`docs/OPEN_QUESTIONS.md#oq-006`), so in this checkout automatic download cannot succeed until the real repository is supplied; PATH/`binary.path` overrides still work.
- **No `folds.scm` support in Zed:** request-block folding comes from the outline query and (from M5) LSP folding ranges. `folds.scm` is not used because Zed does not load it yet (`docs/DECISIONS.md#D-023`).
- **Grammar highlighting gap:** the reused tree-sitter grammar recognises `#` comments only and requires a known HTTP verb. `//` comments and requests with an omitted/custom method are understood by the Rust parser but are not syntax-highlighted; outline and runnables are anchored on `###` separators so those requests still appear and can be sent (`docs/DECISIONS.md#D-017`).
- **Editor visibility depends on Zed's LSP support.** Completion, hover, definition/references/rename and code actions are implemented in the language server, but acceptance in the editor depends on which LSP requests Zed surfaces. Completion covers HTTP methods, common headers/values and `{{...}}` expressions (file variables, active-environment/`$shared` names, system variables and `@name` request paths); hover masks secrets; navigation and code actions carry names/ranges only. Diagnostics, document symbols, folding, code lenses and request execution are available. `Convert cURL to request` replaces a selected command with `.http` text via a UTF-16-safe edit (`docs/DECISIONS.md#D-082`).
- **`# @env <name>` is parsed but not applied.** The active environment changes through settings, a code action or `restclient.switchEnvironment`; use one of those until the directive is wired (`docs/DECISIONS.md#D-078`).
- **`restclient.clearHistory` drops cached records and the persistent history file.** Already-written `.httpresp` files and in-flight requests are untouched; delete response files yourself if needed.

---

## Repository layout

```text
extension.toml, src/           Zed WASM extension (language registration, LSP resolution,
                               checksummed download, settings forwarding)
languages/                     Tree-sitter grammars and editor queries (M1)
crates/restclient-syntax/      Pure .http parser, AST, spans, diagnostics (M2)
crates/restclient-core/        Pure variables, environments, response store (M3)
crates/restclient-http/        Transport trait, native HTTP engine (M4)
crates/restclient-lsp/         Native language server (M5+)
crates/restclient-cli/         restclient CLI (M4+)
tests/fixtures/                .http corpora and snapshots
docs/                          This documentation set
.github/workflows/             ci.yml, audit.yml, release.yml
scripts/                       Release packaging + SHA256SUMS generator and tests
```

---

## Development

Requires Rust 1.100.0 (pinned in `rust-toolchain.toml`) with the `wasm32-wasip2` target for extension builds.

```sh
cargo check --workspace --all-targets
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo doc --workspace --no-deps
cargo build --release --target wasm32-wasip2 -p restclient-ext
```

CI runs these on Linux, macOS and Windows (see `.github/workflows/ci.yml`). `cargo deny check` and `cargo audit` run in `audit.yml`. Local environment limitations are recorded honestly in `docs/STATE.md`.

---

## License

Licensed under either of [Apache License 2.0](LICENSE-APACHE) or [MIT](LICENSE-MIT), at your option. The Zed extension uses the same dual license, satisfying the [extension license requirements](https://zed.dev/docs/extensions/publishing/license-requirements.md).
