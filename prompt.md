# PROMPT: Build "REST Client" for the Zed editor (100% Rust)

> Goal: a Zed port of [Huachao/vscode-restclient](https://github.com/Huachao/vscode-restclient). Write `.http` / `.rest` files, send requests from the editor, and inspect responses. Everything (extension, language server, CLI, parser, HTTP engine) is written in Rust.

You are a senior Rust engineer. Read this whole document before writing any code. Follow the **Working Rules** (section 12) strictly. Deliver the work milestone by milestone (section 11).

---

## 1. Platform reality (read first, this shapes the whole design)

Zed is not VS Code. These constraints are hard facts and the architecture is built around them:

1. **Zed extensions are WebAssembly.** They compile to `wasm32-wasip2` with the `zed_extension_api` crate (crate-type `cdylib`) and run in a sandbox. They can provide: languages (tree-sitter grammars and queries), themes, snippets, debuggers, MCP servers, and language servers.
2. **There is no webview, no custom panel, no sidebar and no command-palette contribution API** for extensions. A VS Code style "response preview tab" cannot be built inside the extension itself.
3. **Language servers must not be bundled in the extension.** The extension must either find the binary on the user's `PATH` (via `Worktree::which`) or download it (GitHub releases via `zed::latest_github_release` + `zed::download_file` + `zed::make_file_executable`).
4. `std::env::var` and `cfg!` do not behave normally inside the WASM extension. Use the Zed API (`current_platform`, `Worktree::shell_env`, `LspSettings`) instead.
5. Extension IDs and names must not contain the words "zed" or "extension". Extension code must use an accepted open-source license (MIT or Apache-2.0 are fine; use `MIT OR Apache-2.0`).
6. **Runnables:** a language can ship `runnables.scm`, which emits tags (for example `http-request`) and exposes `$ZED_ROW`, `$ZED_FILE`, `$ZED_SYMBOL` etc. to user-defined tasks in `.zed/tasks.json`. This gives a gutter "run" button per request with zero LSP involvement.
7. **Code lens:** Zed can render LSP code lenses and routes clicks through `workspace/executeCommand`. It is off by default; the user enables it with the `code_lens` setting. Treat code lens as an enhancement and keep a working fallback (runnables, code actions) for users who have it off. Verify current behaviour against Zed's docs/source before depending on it.

> The agent must re-verify these facts against the current Zed docs (`zed.dev/docs/extensions/*`) and `docs.rs/zed_extension_api` before implementing. If anything has changed, update this design and note the change in `docs/DECISIONS.md`.

### Consequence: three-tier architecture

```
┌────────────────────────── Zed ──────────────────────────┐
│                                                          │
│  [Tier 1] WASM extension  (crates/restclient-ext)        │
│   • registers language "HTTP" + grammar + queries        │
│   • resolves/downloads the LSP binary                    │
│   • runnables.scm → gutter ▶ buttons                     │
│                │ stdio (LSP)                             │
│                ▼                                         │
│  [Tier 2] Native language server (crates/restclient-lsp) │
│   • diagnostics, completion, hover, symbols, code lens   │
│   • executeCommand: send / cancel / save / copy-as-curl  │
│   • owns the HTTP engine, cookie jar, history, env       │
│   • writes responses to files + asks Zed to open them    │
│                │ library calls                           │
│                ▼                                         │
│  [Tier 3] Core libraries (restclient-core, -http)        │
│   • parser, AST, variable engine, request executor       │
│                                                          │
│  [Tier 3b] CLI `restclient` (crates/restclient-cli)      │
│   • same core, used by tasks.json fallback and CI        │
└──────────────────────────────────────────────────────────┘
```

---

## 2. Repository layout (Cargo workspace)

```
restclient-zed/
├── Cargo.toml                    # workspace, shared lints, shared deps
├── rust-toolchain.toml           # pinned stable + wasm32-wasip2 target
├── deny.toml                     # cargo-deny: licenses, advisories, bans
├── clippy.toml / rustfmt.toml
├── extension.toml                # Zed manifest (at repo root, required)
├── Cargo.toml  (extension crate is the root package OR workspace member; see note)
├── src/lib.rs                    # WASM extension entry (Tier 1)
├── languages/
│   ├── http/
│   │   ├── config.toml           # name="HTTP", path_suffixes=["http","rest"], comments "#"
│   │   ├── highlights.scm
│   │   ├── injections.scm        # JSON / XML / GraphQL / form bodies by Content-Type
│   │   ├── outline.scm           # requests + @name for the outline panel
│   │   ├── runnables.scm         # emits tag "http-request"
│   │   ├── brackets.scm
│   │   ├── indents.scm
│   │   └── folds.scm
│   └── http-response/            # language for saved response documents
│       ├── config.toml           # suffix "httpresp"
│       └── highlights.scm, injections.scm
├── snippets/http.json            # common snippets (GET, POST json, multipart, auth…)
├── crates/
│   ├── restclient-syntax/        # lexer + error-tolerant parser + AST + spans (no I/O)
│   ├── restclient-core/          # variables, environments, request model, assertions (no I/O)
│   ├── restclient-http/          # executor: reqwest/hyper+rustls, auth, cookies, proxy, TLS
│   ├── restclient-lsp/           # binary `restclient-lsp`
│   └── restclient-cli/           # binary `restclient`
├── fuzz/                         # cargo-fuzz targets (parser, variable interpolation)
├── tests/fixtures/               # .http corpora + expected snapshots
├── docs/
│   ├── ARCHITECTURE.md  DECISIONS.md  SYNTAX.md  SETTINGS.md  SECURITY.md
├── .github/workflows/            # ci.yml, release.yml, audit.yml
└── README.md  LICENSE-MIT  LICENSE-APACHE  CHANGELOG.md
```

Grammar decision: **start by reusing a maintained tree-sitter HTTP grammar pinned to an exact commit** (declared in `extension.toml` under `[grammars.http]`). Only fork or write a custom grammar if gaps block requirements. Record this in `docs/DECISIONS.md`. The tree-sitter grammar is for editor highlighting/queries only. The **LSP and CLI use the hand-written Rust parser** (`restclient-syntax`) as the single source of truth for semantics. Add a test that both parsers agree on request boundaries over the fixture corpus.

---

## 3. Feature scope (parity with vscode-restclient)

Priority: **P0** = MVP, **P1** = v1.0, **P2** = later.

### 3.1 Request syntax (P0)
- Request separator `###`; comments with `#` and `//`.
- Request line: `METHOD URL [HTTP/1.1]`; method optional (defaults to GET); URL may wrap onto following lines starting with `?` / `&` / whitespace.
- Headers (`Name: value`), blank line, then body.
- Bodies: raw text, JSON, XML, `application/x-www-form-urlencoded` (including multi-line `&` continuation), `multipart/form-data` with boundary, file inclusion `< ./path/file.json`, file inclusion with variable processing `<@ ./file`, `<@latin1 ./file`.
- Named requests: `# @name login` (and `// @name login`).
- Request-level settings: `# @no-redirect`, `# @no-cookie-jar`, `# @note <text>`, `# @prompt var [description]` (P1).
- GraphQL: body with `X-Request-Type: GraphQL` and optional variables JSON (P1).
- cURL: parse `curl ...` pasted as a request (P1) and **copy request as cURL** (P0).

### 3.2 Variables (P0/P1)
- **File variables:** `@host = https://example.com`, referenced as `{{host}}`; nesting and forward references resolved with cycle detection (diagnostic on cycles).
- **Environment variables:** `$shared` + named environments from settings and/or `.env`-style/JSON files; environment switcher (see 5.4).
- **Request variables (P0):** `{{login.response.body.$.token}}`, `{{login.response.headers.X-Token}}`, `{{login.request.body.*}}`. Support JSONPath (`$.a.b[0]`) and XPath for XML (`//item/@id`), plus `*` for whole body. Use `serde_json_path`, `sxd-xpath` or an equivalent maintained crate.
- **System variables (P0):** `{{$guid}}`, `{{$randomInt min max}}`, `{{$timestamp [offset]}}`, `{{$datetime rfc1123|iso8601 [offset]}}`, `{{$localDatetime ...}}`, `{{$processEnv NAME}}`, `{{$dotenv NAME}}`. (P2: `{{$aadToken}}`, `{{$oidcAccessToken}}`.)
- **Prompt variables (P1):** resolved via an editor prompt. Since there is no input API, implement through LSP `window/showMessageRequest` or `window/showDocument`-based flows, or CLI stdin. If Zed cannot prompt, document the limitation and support env-provided values.
- **Escaping:** `\{{` literal. Unresolved variable → diagnostic *and* the request is blocked from sending (configurable to warn-only).

### 3.3 Authentication (P0/P1)
- Basic: `Authorization: Basic user:pass` is auto base64-encoded; also `Basic user pass` form.
- Digest (P1), Bearer (pass-through), AWS Signature v4 (P1: `Authorization: AWS <access> <secret> [token:..] [region:..] [service:..]`), client TLS certificates per host (P1), custom CA bundle (P1), OAuth/AAD (P2).
- **Secrets must never appear in logs, history or crash output** (see Security).

### 3.4 Response handling (P0)
- Status line, timing breakdown (DNS/connect/TLS/TTFB/download when available, else total), sizes, headers, body.
- Pretty-print JSON/XML/HTML; detect binary and image bodies (don't dump them to text; save to file and show a summary).
- Cookie jar (persisted per workspace in the LSP cache dir, honors `@no-cookie-jar`).
- Redirect policy, timeout, proxy (+ exclude hosts), default headers, HTTP version, gzip/br/deflate decoding.
- Save full response / body only; **request history** (P1) with bounded size and secret redaction; **response assertions are P2** (not in vscode-restclient).

### 3.5 Editor features (via LSP)
| Feature | Priority |
|---|---|
| Diagnostics (syntax, unresolved variables, unknown request names, cycles, bad URLs, duplicate `@name`) | P0 |
| Completion: HTTP methods, common headers + values (MIME types, charsets, auth schemes), variables (file, env, system, request), `@name`-based request-variable paths | P0 |
| Hover: resolved variable value (masked if secret), header docs, system variable docs, response preview for named requests | P1 |
| Go to definition / references / rename for file variables and `@name` | P1 |
| Document symbols (outline): one symbol per request | P0 |
| Folding ranges per request block | P1 |
| Code lens: `Send Request`, `Copy as cURL`, `Cancel`, `Open Last Response` above each request | P0 |
| Code actions: same commands (for users without code lens) + "Extract to file variable", "Convert cURL to request" | P1 |
| Formatting (normalize spacing, header casing optional, JSON body pretty-print) | P2 |
| Semantic tokens for `{{vars}}` (resolved vs unresolved) | P2 |

### 3.6 Explicit non-goals
- Custom webview/panel UI, status-bar environment picker widget, or any API Zed does not expose to extensions.
- JavaScript scripting/pre-request scripts (Postman style). Not in vscode-restclient either.
- Telemetry of any kind.

---

## 4. Response presentation strategy (the key design problem)

Because there is no webview, define a `ResponsePresenter` trait in `restclient-lsp` with pluggable strategies and ship them in this order of preference. Pick the strategy per user setting `presentation` (`"auto"` default):

1. **`document` (preferred):** LSP serializes the response into a plain-text file with the `.httpresp` suffix under `<workspace>/.restclient/responses/<requestname-or-line>-<timestamp>.httpresp` (path configurable; auto-add `.restclient/` to a generated `.gitignore` entry **only with user consent via setting**, never silently edit the user's files). The file layout:
   ```
   HTTP/1.1 200 OK            # status line
   # duration: 123ms  size: 4.1KB  request: login
   content-type: application/json
   ...headers...

   {pretty body}
   ```
   Then request Zed to open it using `window/showDocument` (`external: false, takeFocus: true`). The `http-response` language gives highlighting and injects JSON/XML/HTML for the body.
   - Keep only the last *N* responses per request (default 5); rotate older ones.
   - **Verify at implementation time that Zed honors `window/showDocument`.** If not, fall back to strategy 2 or 3.
2. **`message`:** short summary (status, time, size) through `window/showMessage`/`window/logMessage` plus the response file path; the user opens it manually.
3. **`terminal`:** the `restclient` CLI invoked via `tasks.json` (runnables) prints a formatted response in Zed's terminal. This always works and is the guaranteed fallback.

`workspace/applyEdit` is **not** used to write responses into the user's `.http` buffer unless an explicit opt-in setting is enabled (avoids corrupting requests).

---

## 5. Detailed design

### 5.1 `restclient-syntax` (parser)
- Hand-written, **error-tolerant, lossless-ish**: every node carries byte `Span`s; the parser never panics and always returns `(Ast, Vec<Diagnostic>)`.
- Line-oriented state machine: file → blocks split by `###` → (comments/directives, variable declarations, request line, headers, body).
- Public API sketch:
  ```rust
  pub struct Document { pub items: Vec<Item>, pub source_len: usize }
  pub enum Item { FileVariable(FileVar), Request(RequestBlock) }
  pub struct RequestBlock {
      pub span: Span, pub name: Option<Spanned<String>>,
      pub directives: Vec<Directive>, pub method: Spanned<Method>,
      pub target: Spanned<Template>, pub version: Option<Spanned<String>>,
      pub headers: Vec<Header>, pub body: Option<Body>,
  }
  pub struct Template { pub parts: Vec<TemplatePart> }          // Text | Var(VarRef)
  pub enum Body { Raw(Template), File{path:Template, process_vars:bool, encoding:Option<String>},
                  Form(Vec<Field>), Multipart{boundary:String, parts:Vec<Part>} }
  ```
- Position utilities: byte offset ↔ LSP `Position` (UTF-16 code units!) conversions, tested with multi-byte/emoji content and CRLF files.
- Incremental parsing is **not** required initially; a full reparse of a typical file must take < 1 ms per 1000 lines (benchmark with `criterion`).

### 5.2 `restclient-core`
- `Resolver`: resolution order = request-scoped prompt → file variables → selected environment → `$shared` env → system variables; request variables resolved lazily from the in-memory `ResponseStore`.
- `ResponseStore`: map `request name → (RequestSnapshot, ResponseSnapshot)`; resolving `{{login...}}` when `login` has not been run yields a typed error `NotYetExecuted("login")` and a diagnostic/quick-fix "Run `login` first". Optionally **auto-run dependencies** (setting `autoRunDependencies`, default false in P0).
- `Environment` loading and merging from (highest priority first): LSP `workspace/configuration` (`restclient.environments`), `.zed/restclient.env.json`, `.env`. Hot-reload on `workspace/didChangeWatchedFiles`.
- Secrets: mark variables from `$processEnv`/`$dotenv`/names matching `(?i)(secret|token|password|key|authorization)` as sensitive → masked in hover, history, logs.
- Pure functions, zero I/O, `#![forbid(unsafe_code)]`, fully unit-tested.

### 5.3 `restclient-http` (executor)
- Async with `tokio` + `reqwest` (`rustls-tls`, `gzip`, `brotli`, `deflate`, `cookies` via own `cookie_store` so jar semantics are under our control, `stream`). No OpenSSL dependency (keeps cross-compilation simple).
- Trait seam for testing: `trait Transport { async fn send(&self, req: PreparedRequest, opts: &SendOptions) -> Result<RawResponse, SendError>; }` with a real impl and a mock.
- Cancellation via `tokio_util::sync::CancellationToken`; one in-flight request per code-lens click; concurrent requests allowed, keyed by request id.
- Timeouts: connect / total / (optional) read, defaulting to vscode-restclient behaviour (`timeoutinmilliseconds`: 0 = none). Max response body size cap (default 50 MB, configurable) with truncation notice.
- Timing: use a custom connector layer to capture DNS/connect/TLS durations when feasible; otherwise report total + TTFB.
- Proxy: `http_proxy` / `https_proxy` env, explicit setting, `excludeHostsForProxy`.
- TLS: default **verify on**; per-host `rejectUnauthorized=false` only via explicit settings and flagged with a warning diagnostic. Client certs (PEM/PFX) and extra CA files.
- Errors are `thiserror` enums with user-readable `Display` and machine-readable kinds (dns, connect_refused, tls, timeout, cancelled, body_too_large, …).

### 5.4 `restclient-lsp`
- Stack: `tokio` + `tower-lsp-server` (maintained fork) **or** `lsp-server` + `lsp-types`; decide in `DECISIONS.md` (prefer the one with the best maintenance/health at implementation time). `tracing` + `tracing-subscriber` writing to stderr (Zed shows it in its LSP logs); never log to stdout.
- Capabilities: `textDocumentSync` (incremental), `completionProvider` (triggers: `{`, `$`, `.`, ` `, `:`), `hoverProvider`, `documentSymbolProvider`, `foldingRangeProvider`, `codeLensProvider` (resolve: false), `codeActionProvider`, `definitionProvider`, `referencesProvider`, `renameProvider` (prepare: true), `executeCommandProvider`, `workspace.didChangeWatchedFiles`.
- Commands (`workspace/executeCommand`): `restclient.send {uri, requestIndex|line}`, `restclient.sendAll {uri}`, `restclient.cancel {id}`, `restclient.copyAsCurl {uri, line}` (writes to `window/showDocument` of a temp file or `window/showMessage` with the command, since clipboard access is not guaranteed; optionally use `arboard`-style clipboard crate on the native side only if it works headless), `restclient.openLastResponse`, `restclient.switchEnvironment {name}`, `restclient.clearCookies`, `restclient.clearHistory`.
- **Environment switching UX:** no status bar widget is possible, so expose it as (a) a code action `Switch environment → <name>` on any line, (b) setting `restclient.activeEnvironment`, (c) a `# @env staging` file-level directive override. Document all three.
- Document state: rope-based or `String` + line index; debounced diagnostics (≈150 ms); all long operations off the main loop; request execution never blocks LSP message handling.
- Progress: report with `window/workDoneProgress` while a request is in flight; final result summarized in `window/showMessage` (status + time + size).
- Settings (`workspace/configuration`, section `restclient`), mapped from Zed's `lsp.restclient-lsp.settings`:
  `followRedirect`, `timeoutMs`, `defaultHeaders`, `proxy`, `excludeHostsForProxy`, `rememberCookies`, `environments`, `activeEnvironment`, `presentation`, `responseDir`, `maxResponses`, `maxBodyBytes`, `rejectUnauthorized`, `certificates`, `autoRunDependencies`, `unresolvedVariables` (`block|warn`), `historyEnabled`.
- Robustness: malformed LSP input never crashes the server; panics are caught per-request (`catch_unwind` at the handler boundary, logged, and surfaced as an error response).

### 5.5 `restclient-cli`
- `restclient send <file> [--line N | --name NAME | --all] [--env NAME] [--format pretty|raw|json] [--output PATH] [--no-color] [--fail-on-http-error]`
- `restclient curl <file> --line N` (print cURL), `restclient check <file>` (parse + diagnostics, nonzero exit on errors; usable in CI), `restclient envs`.
- Same crates as the LSP. Exit codes documented.
- Used by the Zed tasks fallback:
  ```json
  [
    { "label": "REST: Send request", "command": "restclient",
      "args": ["send", "$ZED_FILE", "--line", "$ZED_ROW"], "tags": ["http-request"], "reveal": "always" },
    { "label": "REST: Send all", "command": "restclient",
      "args": ["send", "$ZED_FILE", "--all"], "reveal": "always" }
  ]
  ```

### 5.6 WASM extension (`src/lib.rs`)
- Implements `zed::Extension`:
  - `language_server_command`: order of resolution → (1) user override via `LspSettings::for_worktree(...).binary.path`, (2) `worktree.which("restclient-lsp")`, (3) cached download in the extension dir, (4) download latest GitHub release asset matching `current_platform()` (OS × arch), verify checksum (`SHA256SUMS` asset), `make_file_executable`, delete old versions, and report progress via `set_language_server_installation_status`.
  - `language_server_initialization_options` / `language_server_workspace_configuration` to forward `lsp.restclient-lsp.settings`.
- Keep the WASM crate tiny, with no heavy dependencies and no `unsafe`.
- Asset naming contract (shared with `release.yml`): `restclient-lsp-<version>-<target-triple>.{tar.gz|zip}` + `SHA256SUMS`.
- `extension.toml` declares: `[grammars.http]` (repo + pinned `rev`), `[language_servers.restclient-lsp]` with `languages = ["HTTP"]`, and metadata (id `rest-client`, schema_version 1, authors, repository, license).

---

## 6. Security requirements (non-negotiable)

1. **No secrets in logs/history/response files:** redact `Authorization`, `Proxy-Authorization`, `Cookie`, `Set-Cookie`, `X-Api-Key`, and any variable marked sensitive; setting to opt in to unredacted history.
2. **File inclusion** (`< ./file`): resolve relative to the `.http` file's directory, canonicalize, and reject paths that escape the workspace unless `allowExternalFiles` is true. Detect symlink escapes.
3. **Variable blocking:** unresolved `{{var}}` never sent literally by default.
4. **TLS verification on by default**; disabling is explicit, per host, and always produces a visible warning diagnostic.
5. **Host safety:** optional `confirmHosts` allow-list prompt for first-time hosts (P1) because opening an untrusted `.http` file and clicking "Send" can reach internal networks (SSRF-like). Always show the target host in the response summary.
6. Response files and history are written with user-only permissions (`0600`/`0700` on Unix).
7. Dependencies audited in CI (`cargo audit`, `cargo deny`). Pin GitHub Actions by SHA. Release artifacts get checksums (and provenance/attestation if available).
8. Write `docs/SECURITY.md` with the threat model and vulnerability-reporting instructions.

---

## 7. Engineering standards

- **Rust:** edition 2021 or newer, pinned stable toolchain in `rust-toolchain.toml`, declared MSRV tested in CI.
- **Lints:** workspace-level `[lints]` with `unsafe_code = "forbid"` (except where strictly impossible; none expected), `clippy::pedantic` warn with justified `allow`s, `missing_docs` warn on public items, `rustfmt` enforced. CI fails on warnings.
- **Errors:** `thiserror` in libraries, `anyhow` only in binaries' `main`. No `unwrap()`/`expect()` in non-test code (`clippy::unwrap_used` deny).
- **Async hygiene:** no blocking calls on the runtime; bounded channels; structured cancellation.
- **Observability:** `tracing` spans per request (with redaction), configurable log level via `RESTCLIENT_LOG`.
- **API design:** small public surfaces, `#[non_exhaustive]` on public enums/structs that may grow, semver discipline (`cargo-semver-checks` for library crates if published).
- **Docs:** rustdoc with examples that are doctested; `docs/` kept in sync; every user-visible setting documented in `SETTINGS.md` with defaults.
- **Dependencies:** minimal, maintained, license-compatible (`deny.toml`); no OpenSSL.

### Testing pyramid
1. **Unit tests** everywhere in `syntax`/`core`.
2. **Snapshot tests** (`insta`) for parser AST, diagnostics, completion lists, hover output, response serialization, cURL generation.
3. **Property tests** (`proptest`): parser never panics, spans are in-bounds and on char boundaries, `parse → print → parse` round-trip stability for the canonical formatter, position conversion round-trips.
4. **Fuzzing** (`cargo-fuzz`): parser, template interpolation, JSONPath/XPath evaluators, multipart builder. Run a short fuzz smoke job in CI.
5. **Integration tests** with `wiremock`/a local `axum` server: redirects, cookies, gzip/br, multipart, digest auth, timeouts, cancellation, proxy, TLS (self-signed via `rcgen`), large bodies.
6. **LSP protocol tests:** spawn the server in-process over an in-memory transport; scripted initialize → didOpen → completion/hover/codeLens/executeCommand flows with golden transcripts.
7. **Compatibility corpus:** copy real-world examples from the vscode-restclient README/docs into `tests/fixtures/compat/` (respecting its license/attribution) and assert expected parse results.
8. **Benchmarks** (`criterion`): parse 10k-line file, variable resolution, completion latency (target p95 < 20 ms on a 5k-line file).
9. **Manual QA checklist** `docs/QA.md`: install as dev extension in Zed on macOS, Linux, Windows.

### CI/CD (GitHub Actions)
- `ci.yml`: fmt, clippy (`-D warnings`), tests on {ubuntu, macos, windows}, MSRV build, `wasm32-wasip2` build of the extension, doc build, fuzz smoke, coverage (`cargo-llvm-cov`, report only).
- `audit.yml`: scheduled `cargo audit` + `cargo deny`.
- `release.yml`: on tag `v*`, build `restclient-lsp` and `restclient` for `x86_64/aarch64-apple-darwin`, `x86_64/aarch64-unknown-linux-gnu` (+ musl), `x86_64/aarch64-pc-windows-msvc`; package, generate `SHA256SUMS`, upload to the GitHub release. Provide the exact asset-name contract from 5.6.
- Conventional commits + `CHANGELOG.md` (keep-a-changelog).

---

## 8. Zed-side user configuration to document in README

```jsonc
// settings.json
{
  "code_lens": true,                       // enables ▶ Send Request lenses (verify exact key in current Zed docs)
  "lsp": {
    "restclient-lsp": {
      "settings": {
        "followRedirect": true,
        "timeoutMs": 30000,
        "presentation": "document",
        "environments": {
          "$shared": { "version": "v1" },
          "dev":     { "host": "http://localhost:8080", "token": "dev-token" },
          "prod":    { "host": "https://api.example.com" }
        },
        "activeEnvironment": "dev"
      }
    }
  },
  "file_types": { "HTTP": ["http", "rest"] }
}
```
Also document: the `tasks.json` fallback (5.5), a keymap example binding `task::Spawn` for "REST: Send request", and how to install the LSP manually (`cargo install --path crates/restclient-lsp`).

---

## 9. Compatibility & naming

- Extension id: `rest-client`; display name: **REST Client**; LSP binary: `restclient-lsp`; CLI: `restclient`; language name: `HTTP` (check for clashes with already-published Zed HTTP extensions and either coordinate, or name it `HTTP (REST Client)` and record the decision).
- Syntax is **a superset-compatible subset of vscode-restclient**. Anything intentionally different goes in `docs/SYNTAX.md` under "Differences from VS Code REST Client".
- Credit the original project in the README; do not copy its source code (it is MIT but write from the spec/behaviour; reuse only documented examples with attribution).

---

## 10. Definition of Done (project level)

- A user can install the extension from the dev-extension flow, open `.http`, see highlighting, click ▶ (runnable) or a code lens, and see the response in an opened `.httpresp` document (or the terminal fallback).
- P0 feature table is complete and covered by tests; P1 behind clearly documented status.
- CI is green on all three OSes; release workflow produces signed-by-checksum artifacts; the extension downloads and runs them.
- `clippy -D warnings`, `fmt`, `audit`, `deny` all pass. Zero `unwrap` in non-test code. Fuzzers run clean for ≥ 10 minutes each.
- Docs complete (README, ARCHITECTURE, SYNTAX, SETTINGS, SECURITY, QA, DECISIONS).

---

## 11. Milestones (deliver in order; stop and summarize after each)

| # | Milestone | Acceptance |
|---|---|---|
| M0 | Workspace scaffold, toolchain, lints, CI skeleton, `docs/DECISIONS.md` with verified Zed API facts | CI green; empty crates compile; wasm target builds |
| M1 | Language support: `languages/http`, grammar pin, highlights/outline/runnables/injections, snippets | Dev extension shows highlighting + outline + ▶ per request |
| M2 | `restclient-syntax` parser + snapshot/proptest/fuzz | All P0 syntax parsed; no panics under fuzz |
| M3 | `restclient-core` variables/environments/request variables | Resolver fully tested, cycle detection, masking |
| M4 | `restclient-http` executor + `restclient-cli send` | Integration tests vs local server pass; CLI works from `tasks.json` |
| M5 | `restclient-lsp` base: sync, diagnostics, symbols, folding | LSP transcript tests pass |
| M6 | LSP execution: code lens, commands, `ResponsePresenter` (document/message), cancel, progress | Send from lens opens `.httpresp`; fallback verified |
| M7 | WASM extension binary management + release workflow + checksum verification | Fresh machine installs and runs LSP automatically on all OSes |
| M8 | Completion, hover, definition/rename, code actions (env switch, copy cURL) | Golden tests + latency benchmarks |
| M9 | P1 features: auth (digest/AWS/client certs), GraphQL, cURL import, history, prompts | Per-feature integration tests |
| M10 | Hardening: security review checklist, docs, QA matrix, 1.0 release candidate | Section 10 satisfied |

---

## 12. Working Rules for the agent

1. **Never invent APIs.** Before using `zed_extension_api`, `tower-lsp-server`, `reqwest`, etc., check the exact version's docs (docs.rs) and pin versions in the workspace `Cargo.toml`. If an API is uncertain, write a small spike, test it, and record the result in `docs/DECISIONS.md`.
2. **Verify Zed-specific assumptions** listed in section 1 (especially `window/showDocument`, code lens setting names, runnable tags/env variables, and extension publishing rules) against current Zed documentation. If reality differs from this prompt, adapt the design and say so explicitly.
3. Work **milestone by milestone**. For each: (a) restate the plan briefly, (b) write the code and tests together, (c) run `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, (d) summarize what changed, what was verified, what remains.
4. Prefer small, reviewable commits using Conventional Commits.
5. Do not add features outside the scope table without recording the reason in `DECISIONS.md`.
6. If a requirement conflicts with a platform limitation, **do not silently drop it**: document the limitation, implement the best fallback, and add it to the "Known limitations" section of the README.
7. Ask me before: changing the architecture tiers, adding a dependency with a non-permissive license, adding network calls other than the user's requests and release downloads, or anything that touches user files outside the configured response directory.
8. Output complete files (no `// ...rest unchanged` placeholders) unless explicitly editing a small region.

---

## 13. Open questions to resolve during M0 (record answers in DECISIONS.md)

1. Does the current Zed release honor `window/showDocument` for opening a workspace file at a given range?
2. Exact setting key/value for enabling code lens, and whether lens clicks pass arguments through `workspace/executeCommand` for third-party servers.
3. Can the language server prompt the user (for `@prompt` variables) through any supported LSP request in Zed? If not, which fallback is acceptable?
4. Clipboard: is there a supported path for "Copy as cURL" (LSP-side clipboard crate vs. opening a scratch document)?
5. Grammar choice: reuse an existing tree-sitter HTTP grammar vs. own grammar (license, maintenance, coverage of `###`, `@name`, `<` includes, multipart).
6. Is there an existing published Zed HTTP/REST extension whose language name or file suffixes would collide with ours?

Start with **M0**. Do not begin M1 until M0's verified findings are written down.
