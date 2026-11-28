# SETTINGS

Every user-visible setting, where it lives, and its default.

> **Status:** This documents the settings **specified** in `prompt.md` §5.4, §5.5, §6 and §8. The M8 language server reads request-execution, environment and presentation settings and implements the editor commands below; certificates, structured history and host confirmation remain milestone-gated. Defaults come from the design spec; entries marked *not specified* have no default in the spec and will be fixed when the owning milestone lands.

---

## 1. Where settings live

All REST Client behaviour is configured through Zed's `settings.json`, under the `restclient-lsp` language server entry:

```jsonc
{
  "lsp": {
    "restclient-lsp": {
      "settings": {
        // REST Client settings go here
      }
    }
  }
}
```

Zed forwards this object to the LSP through `workspace/configuration` (`prompt.md` §5.4). Two Zed-level settings also matter: `code_lens` and `file_types` (section 2).

**Environment precedence** (highest first), from `prompt.md` §5.2:

1. LSP configuration (`lsp.restclient-lsp.settings.environments` in Zed `settings.json`)
2. `.zed/restclient.env.json` in the workspace
3. `.env` in the workspace

`$shared` is merged into every named environment; the named environment wins on conflicts. Files are hot-reloaded when Zed reports `workspace/didChangeWatchedFiles`.

---

## 2. Zed editor settings

| Setting | Type | Default | Status | Description |
|---|---|---|---|---|
| `code_lens` | `"off" \| "on" \| "menu"` | `"off"` | Verified (`D-003`) | Enables LSP code lenses (`Send Request`, `Copy as cURL`, etc.) above requests. Use `"on"` to show them inline, or `"menu"` to place them in the code-action menu. Runnables and code actions remain available when off. |
| `file_types` | object | none | P0 | Map the language to file suffixes: `"HTTP (REST Client)": ["http", "rest"]`. |
| `lsp.restclient-lsp.settings.binary.path` | string | none | M7 | Override the path to the `restclient-lsp` binary. Resolution order: this setting → `worktree.which("restclient-lsp")` → verified cache → checksummed download of the latest stable release. |

`code_lens` is a **string**, not a boolean — `true` is not valid in current Zed (`D-003`).

**Binary resolution (M7, D-067…D-069):** a non-empty `binary.path` always wins; otherwise a binary found on the workspace `PATH` is used; otherwise the extension reuses a cached binary carrying `.sha256-verified`; otherwise it downloads the release archive and its `SHA256SUMS`, verifies the archive before extraction, and caches the verified binary. Set `binary.path` or install the binary on `PATH` to work offline or on a platform without a release asset. The first automatic install requires network access. Linux auto-install selects the glibc archive because Zed does not report a libc flavour (`docs/OPEN_QUESTIONS.md#oq-006` still tracks the placeholder repository).

The settings object under `lsp.restclient-lsp.settings` is forwarded to the native server both as initialization options and through `workspace/configuration` under the `restclient` section (`D-070`); values are never logged or passed as command arguments.

---

## 3. LSP settings

All keys below belong inside `lsp.restclient-lsp.settings`.

### 3.1 Request execution

| Setting | Type | Default | Status | Description |
|---|---|---|---|---|
| `followRedirect` | boolean | `true` | P0 | Follow HTTP redirects. Per-request override: `# @no-redirect`. |
| `timeoutMs` | number | `30000` | P0 | Total timeout in milliseconds. `0` means no timeout. |
| `defaultHeaders` | object | `{}` | P0 | Headers added to every request. |
| `proxy` | string | none | P0 | Explicit proxy URL. Falls back to `http_proxy` / `https_proxy` environment variables. |
| `excludeHostsForProxy` | array of strings | `[]` | P0 | Hosts that bypass the proxy. |
| `rejectUnauthorized` | boolean | `true` | P0 | Verify TLS certificates. Disabling is explicit, per-host, and emits a visible warning diagnostic. |
| `certificates` | object | `{}` | P1 | Per-host client certificates (PEM/PFX) and extra CA files. |

### 3.2 Cookies and history

| Setting | Type | Default | Status | Description |
|---|---|---|---|---|
| `rememberCookies` | boolean | `true` | P0 | Persist a cookie jar per workspace. Per-request override: `# @no-cookie-jar`. |
| `historyEnabled` | boolean | `true` | P1 | Record bounded persistent request history under `responseDir/history/history.jsonl` with secret redaction. |
| `allowUnredactedHistory` | boolean | `false` | P1 | Explicitly store raw bodies, full URLs including query strings and raw request/response headers. Off by default; never enable it in a shared workspace. |

Persistent history is capped by `maxResponses` entries and is written atomically. Default entries contain request name/method/host, status, size, timing and redacted headers; response bodies are never stored. `allowUnredactedHistory` stores bodies up to 4 KiB (larger ones are truncated or summarized as binary) and replaces the redacted fields with raw values. On Unix the history directory is `0700` and the JSONL file is `0600`.

`restclient.clearCookies` empties the native cookie jar. `restclient.clearHistory` drops cached response records **and deletes the persistent history file**; both commands take no arguments and return `{"cleared": true}`. Clearing history does not delete already-written `.httpresp` files or cancel in-flight requests.

### 3.3 Variables and environments

| Setting | Type | Default | Status | Description |
|---|---|---|---|---|
| `environments` | object | `{}` | P0 | Named environments; `$shared` is merged into each one. |
| `activeEnvironment` | string | none | P0 | Currently selected environment. Can also be changed by a code action or the `restclient.switchEnvironment` command. `# @env <name>` is parsed but not applied by the LSP (D-078). |
| `autoRunDependencies` | boolean | `false` | P0 | Automatically run a named request referenced by a request variable when it has not been run yet. |
| `unresolvedVariables` | `"block" \| "warn"` | `"block"` | P0 | Block sending when a variable cannot be resolved, or only warn. |
| `prompts` | object of strings | `{}` | P1 | Non-interactive values for `# @prompt` variables; secret unless the name is in `publicPrompts`. |
| `publicPrompts` | array of strings | `[]` | P1 | Prompt names whose values are intentionally non-secret. Only names are logged or shown. |

Prompt values are highest-precedence resolver inputs. The LSP also accepts `RESTCLIENT_PROMPT_<NAME>` process variables (upper-case `<NAME>`, non-alphanumeric characters underscore-separated) when `prompts` has no value for that name. Zed cannot render a free-text LSP prompt (`D-010`), so these are the editor-side fallbacks. Prompt values are masked in logs, debug output and histories by default (`D-080`).

The LSP offers one `Switch environment → <name>` code action per configured environment; `$shared` is a value layer and is not selectable. Only names reach the action title and arguments (D-076).

Core exposes this as `UnresolvedPolicy`: `block` returns a typed `Unresolved` error, while `warn` substitutes an empty string during interpolation. Diagnostics stay strict in both modes; cycles, invalid paths and `NotYetExecuted` remain hard errors (D-046).

### 3.4 Response presentation

| Setting | Type | Default | Status | Description |
|---|---|---|---|---|
| `presentation` | `"auto" \| "document" \| "message" \| "terminal"` | `"auto"` | P0 | Strategy for showing a response. `document` writes a `.httpresp` file and opens it with `window/showDocument`; `message` shows a summary and path; `terminal` uses the CLI via a Zed task. Auto picks the first available. |
| `responseDir` | string | `.restclient/responses` | P0 | Directory for generated response files, relative to the workspace root. |
| `maxResponses` | number | `5` | P0 | Number of recent responses kept per request; older files are rotated out. |
| `maxBodyBytes` | number | `52428800` (50 MB) | P0 | Maximum response body size. Larger bodies are truncated with a notice. |

Response files are written when `presentation` resolves to `document` or `message`. `document` also opens the file with `window/showDocument`; `message` shows a status/time/size summary with the response path so the user can open it manually. `terminal` writes no response file and instead uses the CLI runnable from `tasks.json` (section 6). The server never edits `.gitignore` automatically because there is no consent setting yet. Add `.restclient/` yourself if you do not want generated files tracked.

### 3.5 Security and files

| Setting | Type | Default | Status | Description |
|---|---|---|---|---|
| `allowExternalFiles` | boolean | `false` | P0 (planned) | Allow `< ./file` includes to reference paths outside the workspace. Not wired yet: preparation currently rejects all escapes and symlinks. |
| `confirmHosts` | boolean | `false` | P1 | Prompt before first-time contact with a host (SSRF-like protection for untrusted `.http` files). |
| `allowUnredactedHistory` | boolean | `false` | P1 | Explicit opt-in to storing raw bodies, URLs and headers in history; see §3.2. |

See `SECURITY.md` for the threat model behind these settings.

### 3.6 Editor commands

All commands are advertised by `workspace/executeCommand`. Argument shapes are strict: objects contain only the listed keys, and clear commands take no arguments.

| Command | Arguments | Result | Notes |
|---|---|---|---|
| `restclient.send` | `{"uri", "requestIndex" \| "line"}` | `{"id", "queued": 1}` | `line` is 1-based; sends off the LSP message loop. |
| `restclient.sendAll` | `{"uri"}` | `{"queued": n}` | One id per parsed request. |
| `restclient.cancel` | `{"id"}` | `{"id", "cancelled": true}` | Id comes from a send result or code lens. |
| `restclient.copyAsCurl` | `{"uri", "requestIndex" \| "line"}` | redacted cURL text | Opens a scratch document in Zed. |
| `restclient.openLastResponse` | `{"uri", "requestIndex"}` | `{"id", "found", "status"}` | Uses the bounded in-memory record cache. |
| `restclient.switchEnvironment` | `{"name"}` | `{"switched": true}` | Name only; unknown names and stale keys return a fixed `-32602` error. |
| `restclient.clearCookies` | none | `{"cleared": true}` | Empties the native shared cookie jar. |
| `restclient.clearHistory` | none | `{"cleared": true}` | Drops cached records and the persistent history file, not `.httpresp` files. |

Errors never echo a rejected name, URI or value. Code actions expose the same send, copy, cancel, open-response and environment-switch operations without requiring manual command calls (D-076/D-077).

---

## 4. Per-request overrides

Directives in the `.http` file override settings for a single request:

| Directive | Overrides | Status |
|---|---|---|
| `# @no-redirect` | `followRedirect` | P0 |
| `# @no-cookie-jar` | `rememberCookies` | P0 |
| `# @env <name>` | `activeEnvironment` (file-level) | Parsed only; not applied by the LSP (D-078). Use settings, a code action or `restclient.switchEnvironment`. |
| `# @prompt <var> [description]` | Supplies a prompt-style variable | P1 — see `SYNTAX.md` §4 for the Zed limitation |

---

## 5. Complete settings example

Adapted from `prompt.md` §8 with the verified `code_lens` value and collision-free language name:

```jsonc
// ~/.config/zed/settings.json (macOS/Linux)
// %APPDATA%/Zed/settings.json (Windows)
{
  "code_lens": "on",
  "file_types": {
    "HTTP (REST Client)": ["http", "rest"]
  },
  "lsp": {
    "restclient-lsp": {
      "settings": {
        "followRedirect": true,
        "timeoutMs": 30000,
        "presentation": "document",
        "responseDir": ".restclient/responses",
        "maxResponses": 5,
        "maxBodyBytes": 52428800,
        "unresolvedVariables": "block",
        "autoRunDependencies": false,
        "allowExternalFiles": false,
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

Do not put real production secrets in `settings.json` — use `$processEnv`, `$dotenv`, or an untracked environment file (`SECURITY.md`).

---

## 6. Tasks and keybindings (fallback)

`languages/http/runnables.scm` emits a gutter ▶ on every `###` separator with the tag `http-request`, so a runnable works without code lenses or a running language server. Zed binds that tag to a task template; a workspace task with `tags: ["http-request"]` overrides the extension-provided binding (`DECISIONS.md#D-015`). To customise the command, add `.zed/tasks.json` to your workspace:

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

Bind a shortcut to the task in `keymap.json` (verified syntax from `https://zed.dev/docs/tasks.md#custom-keybindings-for-tasks`):

```json
[
  {
    "context": "Workspace",
    "bindings": {
      "alt-r": ["task::Spawn", { "task_name": "REST: Send request" }]
    }
  }
]
```

`$ZED_FILE` (absolute path) and `$ZED_ROW` (current line) are Zed-provided task variables. Quote path variables via `args` — do not embed `$ZED_FILE` unquoted inside a shell command string if paths may contain spaces.

---

## 7. Environment variables

| Variable | Status | Description |
|---|---|---|
| `RESTCLIENT_LOG` | P0 | Log level for the native language server (via `tracing`). Logs go to stderr / Zed's LSP log, never stdout. |
| `http_proxy`, `https_proxy` | P0 | Proxy fallback when `proxy` is not set. |

---

## 8. CLI options

The CLI mirrors the LSP settings where relevant. Full command reference is in `README.md` §"Command line".

| Command | Key options |
|---|---|
| `restclient send <file>` | `--line N`, `--name NAME`, `--all`, `--env NAME`, `--prompt NAME=VALUE` (repeatable), `--public-prompt NAME=VALUE` (repeatable), `--format pretty\|raw\|json`, `--output PATH`, `--no-color`, `--fail-on-http-error` |
| `restclient curl <file>` | `--line N` — print the request as cURL |
| `restclient check <file>` | Parse and report diagnostics; nonzero exit on errors (CI-friendly) |
| `restclient envs` | List available environments |

`send` and `curl` accept `--settings PATH` to load a `settings.json` explicitly; otherwise the nearest ancestor `.zed/settings.json` of the request file is used (or the current workspace for `envs`). Environments are loaded in the precedence order from §1: Zed settings, then `.zed/restclient.env.json`, then workspace `.env`. `--env` overrides `activeEnvironment`. `.env` values are exposed to `$dotenv` and are shared by every environment.

For `send`, prompt values may also arrive as piped `NAME=VALUE` stdin lines (one per line; comments and blank lines are ignored). Flags override stdin, and `--public-prompt` overrides a same-named secret value. Values from `--prompt` and stdin are secret. An absent prompt still fails by default under `unresolvedVariables: "block"`. `curl` does not accept prompt flags; use environments/settings for that command (`D-080`).

`--line N` is **1-based** so Zed's `$ZED_ROW` can be passed through unchanged (`["send", "$ZED_FILE", "--line", "$ZED_ROW"]`); `--name` selects a `# @name`, and `--all` sends every request in document order. With `--output PATH`, a single response is written to that file and `--all` treats `PATH` as a directory, writing zero-padded `<index>-<name>.httpresp` files. `--no-color` is accepted for parity with editor tasks: CLI output is plain text, so colour is never emitted. Error diagnostics go to stderr; response output goes to stdout or `--output`.

Exit codes (stable, also used by CI):

| Code | Meaning |
|---|---|
| 0 | Success |
| 1 | Runtime error (unreadable file, invalid selection, unresolved variable, preparation or transport failure) |
| 2 | Invalid command line arguments (clap) |
| 3 | `check` (or `send`) found error-severity diagnostics |
| 4 | `--fail-on-http-error` matched a 4xx/5xx response |
