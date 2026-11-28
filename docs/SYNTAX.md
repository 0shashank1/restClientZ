# SYNTAX

Reference for `.http` / `.rest` request files.

> **Status:** This documents the **specified** syntax from `prompt.md` §3.1–§3.3 and §9. The hand-written Rust parser (`restclient-syntax`) that implements it is milestone **M2** and is not written yet. Items marked **P1** or **P2** are planned, not available in the M0 scaffold. The tree-sitter grammar in `languages/http` is for editor highlighting only; the Rust parser is the semantic source of truth (see `DECISIONS.md#D-012`).

## Status markers

| Marker | Meaning |
|---|---|
| P0 | Minimum viable product — required before v1.0 |
| P1 | Planned for v1.0 |
| P2 | Later (post-v1.0) |
| — | Available in the scaffold (M0) |

---

## 1. Files, blocks and comments

- Request files use the `.http` or `.rest` suffix. The Zed language name is **`HTTP (REST Client)`** (`DECISIONS.md#D-004`).
- `###` starts a new request block. An optional label may follow on the same line: `### login flow`.
- Comments start with `#` or `//` and run to end of line.
- **Directives** are comments of the form `# @name value` or `// @name value`. They configure the request or declare a name.
- File variables are declarations at the top level (`@host = ...`), not inside a request block.

```
@host = http://localhost:8080        # file variable

### login                            # separator with an optional label
# @name login                        # named request (directive)
POST {{host}}/api/login
Content-Type: application/json

{"user":"dev","pass":"secret"}

###
# @no-redirect                       # request directive
GET {{host}}/api/profile
```

---

## 2. Request line

```text
METHOD URL [HTTP/1.1]
```

- `METHOD` is optional; the default is `GET`.
- `URL` may continue onto following lines that start with `?`, `&`, or whitespace. This is useful for long query strings.
- An explicit protocol version (`HTTP/1.1`) is accepted and optional.

```
GET {{host}}/api/search
    ?q=rest
    &page=2
    &sort=asc
```

```
POST https://example.com/items HTTP/1.1
```

---

## 3. Headers and body

- Headers are `Name: value`, one per line, immediately after the request line.
- A blank line separates headers from the body.
- Body content is whatever follows (raw, JSON, XML, form, multipart, or a file include).
- `Content-Type` determines pretty-printing in the response and editor syntax injection.

```
POST {{host}}/api/items
Content-Type: application/json
Accept: application/json
X-Request-Id: {{$guid}}

{"name": "widget", "qty": 2}
```

### 3.1 Form bodies (`application/x-www-form-urlencoded`)

A form body can span several lines. Each continuation line starts with `&`:

```
POST {{host}}/login
Content-Type: application/x-www-form-urlencoded

user=dev&
pass={{password}}&
remember=true
```

### 3.2 Multipart bodies (`multipart/form-data`)

Supply the boundary in `Content-Type` and use `--<boundary>` delimiters, ending with `--<boundary>--`.

```
POST {{host}}/upload
Content-Type: multipart/form-data; boundary=myBoundary

--myBoundary
Content-Disposition: form-data; name="description"

example payload
--myBoundary
Content-Disposition: form-data; name="file"; filename="payload.json"
Content-Type: application/json

< ./payload.json
--myBoundary--
```

### 3.3 File inclusion (P0)

| Syntax | Meaning |
|---|---|
| `< ./path/file.json` | Insert file bytes verbatim. |
| `<@ ./file` | Insert file contents **with variable processing**. |
| `<@latin1 ./file` | As above, decoding with the `latin1` encoding. |

Paths are resolved against the injected workspace root (callers pass the containing `.http` file's directory), canonicalized, and rejected if they escape it. Symlink components are rejected. The documented `allowExternalFiles` opt-in is not wired yet (`SECURITY.md`).

---

## 4. Directives

| Directive | Priority | Effect |
|---|---|---|
| `# @name <name>` / `// @name <name>` | P0 | Name the request so it can be referenced and used in response filenames. |
| `# @no-redirect` | P0 | Do not follow redirects for this request. |
| `# @no-cookie-jar` | P0 | Do not use or update the cookie jar for this request. |
| `# @note <text>` | P0 | Human-readable note; shown in diagnostics/hover. |
| `# @env <name>` | P0 | File-level environment override (e.g. `# @env staging`). |
| `# @prompt <var> [description]` | P1 | Prompt-style variable; see the Zed limitation below. |

`# @prompt` cannot collect free-form text in Zed: `window/showMessageRequest` only renders predefined buttons (`DECISIONS.md#D-010`). In the editor, provide values through the `prompts` setting, `publicPrompts` names, or `RESTCLIENT_PROMPT_<NAME>` process variables. From the CLI, use `restclient send --prompt NAME=VALUE` (repeatable), `--public-prompt NAME=VALUE`, or piped `NAME=VALUE` stdin lines. Values are secret by default (`D-080`).

---

## 5. Variables

Variables are written `{{name}}`. Resolution order (highest priority first): request-scoped prompt values → file variables → selected environment → `$shared` environment → system variables. Request variables are resolved lazily from the in-memory response store (`prompt.md` §5.2).

### 5.1 File variables (P0)

```
@host = https://example.com
@version = v1
@base = {{host}}/api/{{version}}
```

- Nesting (`@base` above) and forward references are supported.
- Cycles produce a diagnostic; the request is not sent.
- Names are case-sensitive.

### 5.2 Environment variables (P0)

- Environments come from settings (highest priority), `.zed/restclient.env.json`, then `.env` (`SETTINGS.md`).
- `$shared` is merged into every environment; named values override `$shared`.
- Switch environments with a code action, the `activeEnvironment` setting, or `# @env <name>`.

### 5.3 Request variables (P0)

Reference a previously executed named request:

```
{{login.response.body.$.token}}          # JSONPath into a JSON response
{{login.response.headers.X-Token}}       # response header
{{login.request.body.*}}                 # whole request body
{{items.response.body.//item/@id}}       # XPath into an XML response
```

- `$.a.b[0]` is JSONPath; `//item/@id` is XPath 1.0; `*` selects the whole body. Multiple JSONPath/XPath matches are joined with commas; XPath element/text nodes yield their text and attribute nodes their value, while scalar XPath functions such as `count(//item)` return their XPath string form. Invalid paths produce a typed diagnostic.
- If the named request has not run, resolution yields `NotYetExecuted("login")` with a diagnostic and a "Run `login` first" quick fix.
- `autoRunDependencies` (default `false`) can opt in to running dependencies automatically.

### 5.4 System variables (P0 unless noted)

| Variable | Meaning |
|---|---|
| `{{$guid}}` | New UUID. |
| `{{$randomInt min max}}` | Random integer in `[min, max]`. |
| `{{$timestamp [offset]}}` | Unix timestamp, optional offset. |
| `{{$datetime rfc1123\|iso8601 [offset]}}` | Formatted datetime. |
| `{{$localDatetime ...}}` | Local-time variant of `$datetime`. |
| `{{$processEnv NAME}}` | Value of a process environment variable. |
| `{{$dotenv NAME}}` | Value from `.env`. |
| `{{$aadToken}}`, `{{$oidcAccessToken}}` | P2 — OAuth/AAD tokens. |

Values from `$processEnv` / `$dotenv`, and any variable whose name matches `(?i)(secret|token|password|key|authorization)`, are treated as sensitive and masked in hover, history and logs.

### 5.5 Escaping and unresolved variables

- Write `\{{` for a literal `{{` that must not be interpolated.
- Lookup precedence is prompt value (P1) → request-variable expression → file variable → active environment → `$shared` → system variable. A prompt value can therefore override a saved request variable, and a file variable can override an environment value (D-046).
- By default an unresolved variable is a diagnostic **and the request is blocked from sending**. Set `unresolvedVariables` to `warn` to allow sending with a warning (`SETTINGS.md`); interpolation substitutes an empty string, but diagnostics and hard errors (cycles, invalid paths, unexecuted dependencies) are unchanged.

---

## 6. Authentication

| Scheme | Status | Syntax / notes |
|---|---|---|
| Basic | P0 | `Authorization: Basic user:pass` is auto base64-encoded. `Basic user pass` is also accepted. |
| Bearer | P0 | Pass-through: `Authorization: Bearer <token>`. |
| Digest | P1 | `Authorization: Digest user:pass` or `Digest user pass` triggers one RFC 2617/7616 MD5 challenge/response retry (`MD5`/`MD5-sess`, `qop=auth`, `opaque`). Credentials stay out of headers, logs and history. |
| AWS Signature v4 | P1 | `Authorization: AWS <access> <secret> [token:..] [region:..] [service:..]`. |
| Client TLS certificates | P1 | Per-host PEM/PFX via `certificates` setting. |
| Custom CA bundle | P1 | Extra CA files via settings. |
| OAuth / AAD | P2 | `{{$aadToken}}`, `{{$oidcAccessToken}}`. |

Secrets are never written to logs, history or response files unredacted (`SECURITY.md`).

---

## 7. GraphQL (P1)

Set `X-Request-Type: GraphQL` and supply the query as the body; optional variables are supplied as JSON.

```
POST {{host}}/graphql
Content-Type: application/json
X-Request-Type: GraphQL

{
  "query": "query { user(id: 1) { name } }",
  "variables": { "id": 1 }
}
```

The body must be a JSON object with a non-empty string `query`; `variables`, when present, must be an object. Preparation rejects malformed GraphQL bodies with typed errors and supplies `Content-Type: application/json` unless the request already sets one. The `X-Request-Type: GraphQL` header is retained on the wire.

---

## 8. cURL

- **Copy request as cURL** — P0. Zed has no clipboard API for extensions, so `restclient.copyAsCurl` opens a scratch document with the command; the CLI `restclient curl <file> --line N` prints it to stdout (`DECISIONS.md#D-011`).
- **Paste a `curl ...` command as a request** — P1 import. Select the command in the editor and choose `Convert cURL to request`; the pure importer in `restclient-syntax` replaces the selection with `.http` text using UTF-16-safe edits. It understands `-X/--request`, `-H/--header`, `-b/--cookie`, `-u/--user`, `-d/--data*`, `-F/--form`, `-A/--user-agent`, `-e/--referer`, `-I/--head`, shell quoting and `\`-continued lines. `-u user:password` emits `Authorization: Basic user:password` for the preparer to encode. Cookie jar files (`-b @file`) and unknown options are rejected with fixed, value-free errors; the action title never contains pasted values (`DECISIONS.md#D-082`).

---

## 9. Diagnostics (P0)

The language server reports:

- syntax errors,
- unresolved variables,
- unknown request names in request variables,
- variable cycles,
- malformed URLs,
- duplicate `@name` values.

The parser is error-tolerant and never panics; it always returns an AST plus diagnostics (`prompt.md` §5.1).

---

## 10. Complete example

```
@host     = http://localhost:8080
@version  = v1
@token    = {{$processEnv DEV_TOKEN}}

### login
# @name login
POST {{host}}/api/{{version}}/login
Content-Type: application/json

{"user":"dev","token":"{{token}}"}

### profile
GET {{host}}/api/{{version}}/profile
Authorization: Bearer {{login.response.body.$.token}}

### upload
# @no-redirect
POST {{host}}/upload
Content-Type: multipart/form-data; boundary=bound

--bound
Content-Disposition: form-data; name="meta"

{"version":"{{version}}"}
--bound
Content-Disposition: form-data; name="file"; filename="payload.json"
Content-Type: application/json

< ./payload.json
--bound--
```

---

## 11. Differences from VS Code REST Client

This project is a **superset-compatible subset**: the common syntax above is intentionally compatible, but the editor integration differs because Zed is not VS Code.

| Area | VS Code REST Client | This project |
|---|---|---|
| Language name | `HTTP` | `HTTP (REST Client)` to avoid colliding with the published Zed `http` extension (`D-004`). |
| Response preview | Webview tab | `.httpresp` document opened via `window/showDocument`, or a message/terminal fallback (`D-008`). No webview is available to Zed extensions. |
| `@prompt` | Interactive input box | Not possible in Zed; use environment values or CLI stdin (`D-010`). |
| Copy as cURL | Clipboard | Opens a scratch document; CLI prints to stdout (`D-011`). |
| Environment switching | Status-bar picker | Code action, `activeEnvironment` setting, or `# @env <name>` directive. No status-bar widget API. |
| Settings location | VS Code settings | `lsp.restclient-lsp.settings` in Zed `settings.json` (`SETTINGS.md`). |
| Response retention | Varies | Only the last `maxResponses` (default 5) per request are kept. |
| Pre-request scripts | Not supported | Not supported (explicit non-goal; also absent upstream). |
| Telemetry | Varies | None. |

---

## 12. See also

- `README.md` — installation and step-by-step usage
- `SETTINGS.md` — every user-visible setting and its default
- `SECURITY.md` — redaction, file inclusion and TLS guarantees
- `ARCHITECTURE.md` — how the editor, LSP and core crates divide work
