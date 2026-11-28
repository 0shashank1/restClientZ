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

## D-004 Language name avoids published collision (2026-11-27, by OpenCode Agent)
Context: prompt.md §13 Q6 asks whether an existing Zed extension claims `HTTP` or the `http`/`rest` suffixes. The official `zed-industries/extensions` tree lists `extensions/http` (submodule `tie304/zed-http`) whose `languages/http/config.toml` declares `name = "http"` and `path_suffixes = ["http"]`; `extensions/kulala-http` declares language `kulala-http`.
Decision: Name our language exactly `HTTP (REST Client)` and attach the LSP to that name; keep extension id `rest-client`. Declare `path_suffixes = ["http", "rest"]` in M1.
Alternatives: reuse `HTTP` / `http` (rejected: collides with the published extension's language name); use `rest-client` id with default language (rejected: two different LSPs would attach to the same language).
Consequences: README and all `extension.toml`/`config.toml` files must use the exact string `HTTP (REST Client)`.
Verified (2026-11-27): `https://raw.githubusercontent.com/tie304/zed-http/f550b160.../languages/http/config.toml` and `https://api.github.com/repos/zed-industries/extensions/git/trees/main?recursive=1`.
Status: accepted.

## D-005 WASM extension scope in M0 (2026-11-27, by OpenCode Agent)
Context: M0-T4 needs an `extension.toml` and a tiny `zed::Extension` implementation. The published API pin is 0.7.0.
Decision: Implement only `new()` and `language_server_command()`; resolution order is `LspSettings::for_worktree(...).binary.path` → `worktree.which("restclient-lsp")` → error. Cached downloads/checksum verification are M7. `extension.toml` declares only metadata and `[language_servers.restclient-lsp]`; grammar pins arrive in M1.
Alternatives: implement download logic now (rejected: task sizing and no release assets yet).
Consequences: users need `restclient-lsp` on PATH until M7.
Verified (2026-11-27): docs.rs `zed_extension_api` 0.7.0 docs for `Extension`, `LspSettings::for_worktree(&str, &Worktree)`, `CommandSettings { path, arguments, env }`, `Worktree::which(&str)`, `LanguageServerId: AsRef<str>`.
Status: accepted.

## D-006 WASM build cannot be verified locally (2026-11-27, by OpenCode Agent)
Context: AGENTS.md §5 requires `cargo build --release --target wasm32-wasip2` when touching the extension.
Decision: Record the check as failed/unverified in this environment and rely on CI for the real wasm build.
Verified (2026-11-27): `cargo build --release --target wasm32-wasip2 -p restclient-ext` → `error[E0463]: can't find crate for core` with note `the wasm32-wasip2 target may not be installed`; `rustup` is not on PATH and the sysroot only contains `x86_64-unknown-linux-gnu`.
Status: accepted (environment limitation, not a code defect).

## D-007 Pin GitHub Actions by SHA (2026-11-27, by OpenCode Agent)
Context: prompt.md §6 requires all GitHub Actions to be pinned by SHA.
Decision: Use commit SHAs with version comments for `actions/checkout` (3d3c42e...), `actions/cache` (55cc834...), `dtolnay/rust-toolchain` (683b588...), `Swatinem/rust-cache` (d1527c8...), `actions/upload-artifact` (cf430e0...).
Alternatives: floating major tags (rejected: supply-chain risk); no cache action (rejected: slower CI).
Consequences: Dependabot or a manual bump must update the SHA and comment together.
Verified (2026-11-27): Resolved via GitHub REST API `repos/<owner>/<repo>/releases/latest` and `git/ref/tags/<tag>` for checkout v7.0.1, cache v6.1.0, rust-toolchain v1, rust-cache v2.9.3, upload-artifact v7.0.2. Note: `actions/cache` is pinned for future use but not yet referenced.
Status: accepted.

## D-008 Verified Zed fact: window/showDocument works for workspace files (2026-11-27, by OpenCode Agent)
Context: prompt.md §13 Q1 asks whether Zed honors `window/showDocument` with a range.
Decision: Use `document` presentation as the preferred strategy: write `.httpresp` under `<workspace>/.restclient/responses/`, then call `window/showDocument` with `external: false`, `takeFocus: true` and a selection range. Keep `message` and CLI `terminal` fallbacks.
Alternatives: custom webview/panel (rejected: not available to extensions).
Consequences: Response files must be real filesystem paths with `file://` URIs; LSP ranges must be UTF-16.
Verified (2026-11-27): Zed advertises `show_document: Some(ShowDocumentClientCapabilities { support: true })` (`crates/lsp/src/lsp.rs`), registers `on_request::<lsp::request::ShowDocument>` forwarding `uri`, `external`, `take_focus`, `selection` (`crates/project/src/lsp_store.rs`), and `handle_lsp_show_document` opens the absolute path and applies the selection with `point_utf16_to_offset` (`crates/editor/src/items.rs`). Permalink: `https://github.com/zed-industries/zed/tree/ed8dc1b6ca115f3ce70117ebb448dfb61ea030bf`.
Status: accepted.

## D-009 Verified Zed fact: code lens commands and arguments (2026-11-27, by OpenCode Agent)
Context: prompt.md §13 Q2 asks whether lens clicks forward arguments to third-party servers.
Decision: Advertise every command (including `restclient.send`, `restclient.sendAll`, etc.) in `execute_command_provider.commands`, and design command payloads as plain JSON arguments.
Alternatives: rely on `data` resolution only (rejected: Zed validates the command name before sending).
Consequences: Any command missing from capabilities will be skipped with a warning instead of executed.
Verified (2026-11-27): `crates/project/src/lsp_store.rs` at Zed commit `ed8dc1b6` checks `available_commands.contains(&command.command)` and sends `ExecuteCommandParams { command, arguments: command.arguments.clone().unwrap_or_default(), .. }`.
Status: accepted.

## D-010 Verified Zed fact: no free-form prompt through LSP (2026-11-27, by OpenCode Agent)
Context: prompt.md §13 Q3 asks how `@prompt` variables can be resolved.
Decision: Implement `@prompt` via environment-provided values (settings/`.env`) and CLI stdin. In Zed, `window/showMessageRequest` may only offer predefined action buttons, not a text field; document this limitation in README/SETTINGS.md.
Alternatives: `window/showDocument` scratch file for user input (rejected for M0: no save-back protocol; can revisit in M9).
Consequences: `@prompt` is P1 with a documented fallback; P0 requests must not depend on it.
Verified (2026-11-27): Zed registers `on_request::<lsp::request::ShowMessageRequest>` and constructs `LanguageServerPromptRequest::new(level, message, actions, ...)`; `crates/ui_prompt/src/ui_prompt.rs` renders only `PromptButton` actions and no text input. Permalink: `https://github.com/zed-industries/zed/tree/ed8dc1b6ca115f3ce70117ebb448dfb61ea030bf`.
Status: accepted.

## D-011 Copy as cURL fallback (2026-11-27, by OpenCode Agent)
Context: prompt.md §13 Q4 asks for a clipboard path. No extension API exposes the clipboard and a native clipboard tool may be unavailable in Zed's headless/server contexts.
Decision: `restclient.copyAsCurl` writes the cURL command to a scratch document and opens it via `window/showDocument`; the CLI `restclient curl <file> --line N` prints to stdout. No clipboard crate in M0/M6.
Alternatives: `arboard` in the native LSP (rejected for now: headless behaviour and extra dependency; revisit if user demand).
Consequences: "Copy as cURL" is really "Show as cURL" in Zed until a clipboard path is verified; document in README known limitations.
Status: accepted (reversible).

## D-012 Reuse tree-sitter HTTP grammar, pinned (2026-11-27, by OpenCode Agent)
Context: prompt.md §13 Q5 asks whether to reuse or write a grammar.
Decision: Declare `https://github.com/rest-nvim/tree-sitter-http` at commit `e061995f0caf2fa30f68fa1fdf2c08bcbd4629a8` in M1-T1. Write queries ourselves. Keep the Rust parser as semantic source of truth.
Alternatives: custom grammar (rejected: extra maintenance; existing grammar is MIT and actively maintained); fork (rejected: not needed for highlighting).
Consequences: `###` separators appear as `#` comments in the grammar, which is sufficient to anchor runnables in `runnables.scm`; directives/includes/multipart are handled by the Rust parser.
Verified (2026-11-27): GitHub API reports `rest-nvim/tree-sitter-http` MIT, not archived, last push 2025-09-24; pinned commit dated 2024-07-11; grammar.js line 21 defines `comment: token(seq("#", /.*/))`. Also used by the published Zed `http` extension at commit `f550b160`.
Status: accepted.

## D-013 Verified platform facts from Zed docs (2026-11-27, by OpenCode Agent)
Context: prompt.md §1 lists hard platform constraints that shape the architecture.
Decision: Proceed with the three-tier architecture.
Verified (2026-11-27):
- Extensions are WASM `cdylib`s built for `wasm32-wasip2` with `zed_extension_api`; manifest fields and `Extension` registration documented at `https://docs.rs/crate/zed_extension_api/latest`.
- Language metadata lives in `languages/<name>/config.toml`; grammars are declared in `extension.toml` with `repository` + `rev` (`https://zed.dev/docs/extensions/languages.md`).
- `runnables.scm` exposes non-underscore captures as `ZED_CUSTOM_<CAPTURE>` and `@run` marks the button; built-in task variables include `ZED_FILE`, `ZED_ROW`, `ZED_SYMBOL` (`https://zed.dev/docs/tasks.md`).
- Extension repositories must carry an MIT/Apache/etc. license; MIT OR Apache-2.0 satisfies this (`https://zed.dev/docs/extensions/publishing/license-requirements.md`).
- No command-palette contribution API or webview is documented for extensions; response presentation must use documents/messages/tasks.
Status: accepted.

## D-014 extension.toml has no `license` key (2026-11-27, by OpenCode Agent)
Context: prompt.md §8 asks for `extension.toml` metadata including `license`. Zed's current "Developing Extensions" document lists the manifest fields as `id`, `name`, `version`, `schema_version`, `authors`, `description`, `repository`; no `license` field is documented. Licensing is enforced from the LICENSE file at publishing time.
Decision: Keep `extension.toml` without a `license` key; the repository carries `LICENSE-MIT` and `LICENSE-APACHE`. Reality wins over the spec on this point.
Alternatives: add an undocumented `license = "MIT OR Apache-2.0"` key (rejected: could fail manifest validation).
Consequences: none for M0; publishing prerequisites are satisfied by the license files.
Verified (2026-11-27): `https://zed.dev/docs/extensions/developing-extensions.md` ("Directory Structure of a Zed Extension") and `https://zed.dev/docs/extensions/publishing/license-requirements.md`.
Status: accepted.

## D-015 Verified Zed task and keymap syntax for documentation (2026-11-27, by OpenCode Agent)
Context: DOC-1 needed a verified keymap example for `task::Spawn` and the exact runnable-tag override behaviour.
Decision: Document `["task::Spawn", { "task_name": "REST: Send request" }]` under `"context": "Workspace"`, and `tags: ["http-request"]` on the task template. Note that workspace `tasks.json` overrides language-provided tag bindings.
Alternatives: a bare `task::Spawn` string (rejected: opens the picker instead of the named task); an unverified context name (rejected).
Consequences: `docs/SETTINGS.md` §6 and `README.md` step 5 use these exact forms.
Verified (2026-11-27): `https://zed.dev/docs/tasks.md` sections "Custom keybindings for tasks" and "Binding runnable tags to task templates", plus `https://zed.dev/docs/key-bindings.md` (keymap file format and binding syntax). Task variables `ZED_FILE`, `ZED_ROW`, `ZED_SYMBOL` are documented there.
Status: accepted.

## D-016 Verified extension.toml grammar declaration syntax (2026-11-27, by OpenCode Agent)
Context: M1-T1 needed the exact Zed manifest syntax for registering a tree-sitter grammar.
Decision: Use `[grammars.http]` with `repository` and `rev` fields in `extension.toml`. `languages/http/config.toml` (M1-T2) must declare `grammar = "http"` to match this registration name.
Alternatives: a `file://` repository (rejected: not reproducible for users); a branch or tag instead of an exact commit (rejected: prompt.md requires a pinned rev).
Consequences: the grammar name `http` is also used by the published Zed `http` extension, but both point to the same repository and commit, so the grammar content is identical; our language name remains `HTTP (REST Client)` (D-004).
Verified (2026-11-27): `https://zed.dev/docs/extensions/languages.md`, "Grammar" section (`[grammars.gleam] repository = ... rev = "<sha>"`) and "Language Metadata" section (`config.toml` `grammar` must name a registered grammar).
Status: accepted.

## D-017 Verified tree-sitter grammar nodes and highlighting gaps (2026-11-27, by OpenCode Agent)
Context: M1-T2 needed valid highlight queries, so node names and fields had to be read from the pinned grammar rather than invented.
Decision: Write `highlights.scm` and `languages/http/config.toml` against the actual grammar nodes. Anchor future outline/runnables on `comment` nodes (`###` separators) rather than `request` nodes, so method-less requests still work. The Rust parser remains the semantic source of truth.
Alternatives: anchor on `request` nodes (rejected: the grammar requires a method from a fixed list, while our parser allows the method to be omitted); write a custom grammar now (rejected: D-012).
Consequences: `//` comments and requests with an omitted/custom method are understood by the Rust parser but are not highlighted by tree-sitter. This is documented in README "Known limitations" and does not block sending via runnables.
Verified (2026-11-27): `grammar.js` at the pinned commit `e061995...` defines `document`, `comment` (`token(seq("#", /.*/))`), `request` (mandatory `method` from `OPTIONS|GET|HEAD|POST|PUT|DELETE|TRACE|CONNECT|PATCH|LIST`), `method`, `target_url`, `header` (fields `name`/`value`), `variable`, `variable_declaration`, `query_param` (fields `key`/`value`), `form_data`, `external_body` (field `file_path` aliased to `path`), `json_body`, `xml_body`, `graphql_body`, `status_code`, `status_text`, `http_version`. Source: `https://raw.githubusercontent.com/rest-nvim/tree-sitter-http/e061995f0caf2fa30f68fa1fdf2c08bcbd4629a8/grammar.js`.
Status: accepted.

## D-018 Verified tree-sitter predicate support for Zed queries (2026-11-27, by OpenCode Agent)
Context: M1-T3 needed `#match?` to restrict outline items to `###` separators without listing every comment.
Decision: Use standard tree-sitter predicates (`#eq?`, `#match?`) in our `.scm` files; keep helper captures underscore-prefixed so Zed does not expose them as task variables.
Alternatives: capture all comments (rejected: directives and notes would pollute the outline); rely only on LSP document symbols (rejected: outline should work without the LSP).
Consequences: M1-T4 can use the same predicate to anchor ▶ on `###` separators.
Verified (2026-11-27): Zed's language-extension docs use `#eq?` in their `runnables.scm` example; tree-sitter's predicate documentation defines `#match?`; published Zed extensions (e.g. `zig`) use `#match?` in `highlights.scm`.
Status: accepted.

## D-019 Runnable tag and task override (2026-11-27, by OpenCode Agent)
Context: M1-T4 needed a stable tag for the gutter ▶ and a documented way for users to customise the underlying command.
Decision: `runnables.scm` uses `(#set! tag http-request)` on `###` separators with `@run` at the separator. `docs/SETTINGS.md` §6 documents a workspace `.zed/tasks.json` template carrying `tags: ["http-request"]`; it overrides the extension's default binding. Helper captures are underscore-prefixed so they are not exposed as `ZED_CUSTOM_*` variables.
Alternatives: a code-lens-only run button (rejected: unusable with `code_lens: "off"`); capturing request nodes (rejected: D-017).
Consequences: the ▶ appears beside the separator, not the request line. Request line numbers still come from `$ZED_ROW` at send time.
Verified (2026-11-27): `https://zed.dev/docs/extensions/languages.md`, "Runnable code detection" (`@run`, `#set! tag`) and `https://zed.dev/docs/tasks.md`, "Binding runnable tags to task templates".
Status: accepted.

## D-020 Injection language names and body-node limits (2026-11-27, by OpenCode Agent)
Context: M1-T5 needed injection languages for JSON/XML/GraphQL bodies and a way to select them by `Content-Type`.
Decision: Use `#set! injection.language "json" | "xml" | "graphql"` (lowercase) with `#match?` predicates on `Content-Type` / `X-Request-Type` header values, constrained to the corresponding grammar body node. XML and GraphQL highlighting requires the user to have those Zed language extensions installed; no dependency is added to this extension.
Alternatives: human-readable names `"JSON"` etc. (rejected: Zed's built-in injections use lowercase grammar/suffix names); inject every body regardless of node type (rejected: would mis-highlight raw text).
Consequences: bodies not recognised by the pinned grammar (inline JSON without a newline after `{`, XML without a declaration, GraphQL without `query`/`mutation`) are not highlighted; sending still works because the Rust parser is the source of truth.
Verified (2026-11-27): Zed `crates/language/src/syntax_map.rs` resolves injection names through `language_for_name_or_extension`; `available_languages.rs` matches case-insensitively against language name or path suffix (`json`, `xml`, `graphql`). Zed's own `markdown/injections.scm` uses lowercase names (`html`, `yaml`, `toml`). The pinned grammar defines `json_body`, `xml_body`, `graphql_body` with the start requirements noted above.
Status: accepted.

## D-021 Verified query compilation and header-value predicate behaviour (2026-11-27, by OpenCode Agent)
Context: M1-T5 needed evidence that all four `.scm` files are valid and that header-based injections actually match.
Decision: Keep `tests/fixtures/http/queries.http` as the query regression fixture and record the exact verification command in `docs/QA.md` §7. Header-value predicates must not use `^`/`$` because the grammar's `value` token includes leading whitespace and the trailing newline; name predicates may be anchored.
Alternatives: rely only on manual Zed install (rejected: tool not available locally); commit a compiled grammar into the repo (rejected: Zed downloads it from the pinned revision).
Consequences: future agents can reproduce query validation with `tree-sitter-cli` plus a checkout of the pinned grammar; Zed-specific runtime behaviour remains unverified.
Verified (2026-11-27): with `tree-sitter-cli 0.25.10` and the pinned grammar's checked-in `src/parser.c`, `tree-sitter query <file>.scm tests/fixtures/http/queries.http` exited 0 for `highlights.scm` (38 captures), `outline.scm` (10), `runnables.scm` (10) and `injections.scm` (12, all four patterns). An earlier `^application/graphql` predicate matched nothing; removing `^` fixed it, confirming the whitespace/newline behaviour.
Status: accepted.

## D-022 Extension snippet filename (2026-11-27, by OpenCode Agent)
Context: M1-T6 had to reconcile `prompt.md`'s `snippets/http.json` with Zed's actual snippet scope rules and our collision-free language name.
Decision: Ship `snippets/http (rest client).json` and register it in `extension.toml` with `snippets = "./snippets/http (rest client).json"`. Do not create `snippets/http.json`: it would register under the `http` scope and could collide with the published Zed HTTP extension.
Alternatives: keep the spec filename (rejected: snippets would never apply to our language); rename the language to `HTTP` (rejected: D-004).
Consequences: deviations from the architecture sketch are intentional and documented here. Users complete snippet prefixes such as `get`, `postjson`, `multipart`, `bearer` and `var`.
Verified (2026-11-27): `https://zed.dev/docs/snippets` (scope = lowercase language name, e.g. `shell script.json`) and Zed `docs/src/extensions/snippets.md` / `crates/snippet_provider/src/registry.rs` (`file_stem_to_key` uses the file stem directly; `extension.toml` `snippets` field may be a string or list).
Status: accepted.

## D-023 Indentation, brackets and folding (2026-11-27, by OpenCode Agent)
Context: M1-T6 asked for brackets/indents/folds queries. Request bodies are sent verbatim, so auto-indentation inside a body would corrupt the request.
Decision: `indents.scm` uses only `@outdent` on request lines, `###` separators and variable declarations. `brackets.scm` matches `{{`/`}}`; literal brace auto-closing is configured via `brackets` in `config.toml`. Do not add `folds.scm`: Zed does not support it yet, so folding comes from `outline.scm` items plus LSP `foldingRangeProvider` in M5.
Alternatives: `(json_body) @indent` etc. (rejected: would insert spaces into body bytes); ship an ignored `folds.scm` (rejected: dead file).
Consequences: "Folding ranges per request block" in `prompt.md` §4 is P1 and will be delivered by the LSP, not by a tree-sitter query. README known limitations mention this.
Verified (2026-11-27): Zed language-extension docs list `@indent`/`@start`/`@end`/`@outdent` but no fold capture; issue `zed-industries/zed#22703` ("Syntax aware folding (`folds.scm` support)") was still open on 2026-11-27 with PR #61476 pending. `tree-sitter query` compiled the outdent and `{{`/`}}` patterns against the pinned grammar.
Status: accepted.

## D-024 Response language grammar (2026-11-27, by OpenCode Agent)
Context: M1-T7 needed highlighting and body injections for the `.httpresp` documents described in `prompt.md` §4. The pinned `rest-nvim/tree-sitter-http` grammar has a `response` rule only as a status-line *annotation inside a request*; parsing a raw HTTP response with it produced one top-level `ERROR` node and no usable body node.
Decision: Register a second pinned grammar, `[grammars.http_message]` from `https://github.com/x-amz/tree-sitter-http` at `277c2b10257f06f272e5d647acfb19f5b3ef4f4e` with `path = "http_message"`, and add the `HTTP Response (REST Client)` language (`path_suffixes = ["httpresp"]`). Its `response` node exposes `version`, `status`, `reason`, `content_type` and `body` fields. `injections.scm` selects JSON/HTML/XML from Content-Type and sniffs the body's first line when the header is absent.
Alternatives: reuse the `.http` grammar (rejected: no valid parse tree for wire responses); write a new grammar in this repo (rejected: out of scope for M1); drop the response language (rejected: prompt.md §4 requires it).
Consequences: Zed compiles two grammars; both revisions are pinned and must be updated deliberately. The generated `# duration: ...` summary line is parsed as a generic header by this wire grammar (cosmetic only). The grammar is MIT licensed; it is not a Cargo dependency, so `deny.toml` does not list it.
Verified (2026-11-27): parsed a realistic `.httpresp` fixture with `tree-sitter-cli 0.25.10` in the pinned `http_message` checkout — one `(response)` node with named status/header/body children and no ERROR. Repository metadata: MIT, not archived, last pushed 2026-11-04. Zed's `GrammarManifestEntry` supports `path`, and its extension builder compiles `src/parser.c` plus `src/scanner.c`. `tree-sitter query` exited 0 for both new queries against `tests/fixtures/http/response.httpresp` (12 highlight captures, 2 injection captures) and `response-sniffed.httpresp` (6, 2).
Status: accepted.

## D-025 Cross-parser boundary test deferred to M2 (2026-11-27, by OpenCode Agent)
Context: `prompt.md` §2 asks for a test that the tree-sitter grammar and the Rust parser agree on request boundaries. The task was listed as M1-T7b in `docs/TASKS.md`, but `restclient-syntax` is an empty crate until M2-T3, so the test cannot be written or run in M1 without pulling parser work forward.
Decision: Keep the permanent ID `M1-T7b`, but move its checkbox into the M2 list immediately after M2-T7. Close M1-GATE on the query-level evidence only; explicitly record that cross-parser agreement and Zed UI checks are unverified until M2/a real Zed install.
Alternatives: implement the M2 block splitter early (rejected: violates milestone ordering); close M1-GATE with an unchecked task (rejected: gate must be truthful).
Consequences: M2-GATE must not close until M1-T7b passes. No code impact.
Status: accepted.

## D-026 UTF-16 position conversion semantics (2026-11-27, by OpenCode Agent)
Context: M2-T1 introduced byte↔LSP position conversion. UTF-16 offsets cannot address half a surrogate pair, and CRLF line endings have no LSP character position of their own.
Decision: `LineIndex` precomputes line-start byte offsets once per document. Byte offsets clamp down to the preceding UTF-8 char boundary; LSP positions inside a surrogate pair clamp to the start of that character; positions past a line end clamp to the line's content end. `line_byte_range` excludes both `\r` and `\n`. A trailing newline produces one final empty line.
Alternatives: per-character offset map (rejected: unnecessary memory); using `tower-lsp`'s configurable encoding (rejected: our contract is fixed UTF-16 per prompt.md §5.1).
Consequences: parser spans must stay on char boundaries; M2-T8 property tests will assert this. Diagnostics/positions are consistent with LSP clients.
Verified (2026-11-27): six unit tests in `crates/restclient-syntax/src/position.rs` cover emoji (two UTF-16 units), CRLF round-trips, trailing newlines, clamping and inverted spans; `cargo test -p restclient-syntax` passes.
Status: accepted.

## D-027 AST representation details (2026-11-27, by OpenCode Agent)
Context: M2-T2 implemented the AST sketch from `prompt.md` §5.1. The sketch omits some span and ownership details needed by diagnostics and by Clippy's `large_enum_variant` lint.
Decision: `RequestBlock.body` is `Option<Spanned<Body>>` so diagnostics can point at body bytes; `Item::Request` holds `Box<RequestBlock>` because requests are much larger than file variables; `VarRef` stores the raw inner expression (system-variable arguments and request paths are resolved later in `restclient-core`); `TemplatePart::Text` already has `\{{` escapes removed. All growable enums are `#[non_exhaustive]`.
Alternatives: follow the sketch literally (rejected: loses body spans; Clippy fails); parse variable expressions into a richer tree here (rejected: belongs to core, not syntax).
Consequences: parser code in M2-T3…T7 must construct the boxed variant and attach body spans; `Document::requests()` dereferences the box internally.
Status: accepted.

## D-028 Line lexing and block boundaries (2026-11-27, by OpenCode Agent)
Context: M2-T3 needed a structural view of `.http` documents that both the future Rust parser and the cross-parser boundary test (M1-T7b) can use.
Decision: `lex_lines` classifies lines without allocating (`Separator`, `Comment`, `FileVariable`, `Blank`, `Text`), keeps leading whitespace in content spans (indentation is meaningful for URL continuations and verbatim bodies), and excludes CRLF/trailing whitespace. `###` is recognised after optional leading whitespace; a separator title requires whitespace after the hashes. `# @directive` and `// @directive` lines produce `Directive` values with an argument span. `split_blocks` starts a new block at each separator; an empty source produces one block containing the synthetic blank line.
Alternatives: regex splitting (rejected: no byte spans); using tree-sitter from the parser (rejected: architecture invariant 7 keeps tree-sitter editor-only).
Consequences: M2-T4…T7 consume `Block::lines`; M1-T7b can compare `Block::span` with grammar regions. Unknown directive names stay ordinary comments until diagnostics arrive in M2-T7.
Verified (2026-11-27): 20 `restclient-syntax` unit tests pass, covering LF/CRLF, emoji separator titles, directive spans, contiguous block spans and empty input; clippy `-D warnings` clean.
Status: accepted.

## D-029 Request-line and URL-continuation semantics (2026-11-27, by OpenCode Agent)
Context: M2-T4 had to turn a block's first text line into method/target/version while preserving byte spans.
Decision: Recognised verbs map to `Method`; a first token that looks like a target (`http://`, `/`, `{{`, `?`) implies GET; any other first token is kept as `Method::Custom`. A trailing `HTTP/<digits>[.<digits>]` token is the version. Lines immediately after the request line that start with `?`, `&` or whitespace continue the URL and are concatenated without separators; a blank line, comment or header stops continuation. `RequestLine::span` covers the request and continuation lines; the target span excludes the version and line endings. Unmatched `{{` stays literal until M2-T7 diagnostics.
Alternatives: split the request line only on whitespace (rejected: breaks templates with spaces such as `{{$randomInt 1 10}}`); let tree-sitter decide (rejected: architecture invariant 7).
Consequences: M2-T5 consumes the remaining lines as headers/body; M2-T6 extends `parse_template` with `\{{` escaping; M1-T7b can compare request boundaries via block spans.
Verified (2026-11-27): 30 `restclient-syntax` unit tests pass, including implicit GET, custom verbs, versions, variables, CRLF/emoji, indented and `?`/`&` continuations, and comment-only blocks; clippy `-D warnings` clean.
Status: accepted.

## D-030 Header/body parsing and request assembly (2026-11-27, by OpenCode Agent)
Context: M2-T5 had to parse headers and all P0 body forms while keeping byte spans and without resolving variables or touching the filesystem.
Decision: `parse_headers` consumes comment lines, stops at the first line without a colon, and consumes exactly one blank separator. `parse_body` prefers a file include (`<`, `<@`, `<@latin1`) over Content-Type, recognises multipart only when boundary delimiters are present, detects form bodies by media type, and otherwise keeps a lossless raw template (line endings included). Form fields are split on `&` across lines. `parse_request_block` composes the M2-T3/T4/T5 helpers and exposes `request_headers_start` so URL continuations are not mistaken for headers. `header_value_text` now takes the source so variable source text is preserved exactly.
Alternatives: resolving Content-Type variables in syntax (rejected: belongs in `restclient-core`); treating any `multipart/form-data` header as structured even without delimiters (rejected: would lose bytes); storing form values as plain strings (rejected: variables must remain resolvable later).
Consequences: M2-T6 adds file variables and `\{{` escaping; M2-T7 adds diagnostics for malformed headers, missing boundaries and unresolved file includes. File paths are parsed as templates only; resolution and workspace-escape checks stay in the executor.
Verified (2026-11-27): 46 `restclient-syntax` unit tests pass, covering CRLF/emoji-safe spans, exact raw bytes, all three file-include forms, XML-not-file-include, multi-line/single-line forms, quoted multipart boundary, part headers/file include, and assembled requests; clippy `-D warnings` clean.
Status: accepted.

## D-031 File variables, escaping and document assembly (2026-11-27, by OpenCode Agent)
Context: M2-T6 had to finish template parsing and expose a whole-document AST while keeping resolution out of `restclient-syntax`.
Decision: A single backslash immediately before `{{` emits a literal `{{`; paired backslashes leave the first backslash literal and still escape the braces. Variable expressions are trimmed for storage but spans still cover the exact source braces. File variables are `@name = value` lines with case-sensitive ASCII names (`[A-Za-z0-9_-]+`), parsed only before a block's request line; values remain unresolved templates so forward references and nesting are handled by `restclient-core`. `parse_document` emits `Item::FileVariable` and `Item::Request` in source order and records `source_len`.
Alternatives: resolving variables in the syntax crate (rejected: architecture invariant 1); parsing `@name` lines anywhere in a block (rejected: body lines beginning with `@` would be misread); treating `\\{{` as a variable (rejected: inconsistent with the documented escape rule).
Consequences: M2-T7 adds diagnostics for malformed declarations and unmatched braces; M3 adds cycle detection and secret masking. `parse_template` now handles escapes for request lines, headers, bodies and file variables uniformly.
Verified (2026-11-27): 55 `restclient-syntax` unit tests pass, covering escape combinations, emoji/CRLF-safe spans, nested/forward file-variable references, source-order document assembly and variable-only documents; clippy `-D warnings` clean.
Status: accepted.

## D-032 Syntax diagnostics and tolerant document parsing (2026-11-27, by OpenCode Agent)
Context: M2-T7 needed parser diagnostics that the LSP and CLI can render without learning Rust AST types, while preserving the tolerant AST from M2-T1…T6 and guaranteeing the parser never panics on malformed input.
Decision: `diagnostics.rs` reports byte-span diagnostics with stable `DiagnosticCode`s and `Severity`s: unclosed/empty variables, malformed file variables, unknown directives, duplicate request names, missing request lines/targets, empty/invalid header names and multipart boundary/delimiter problems. `parse_document_with_diagnostics` returns `ParseResult { document, diagnostics }` as the full parser contract; `parse_document` remains the AST-only convenience wrapper from D-031. `# @env` is now a recognised `DirectiveKind::Env`. Unknown directive names are warnings; structural problems are errors. Semantic diagnostics (variable cycles, unresolved variables, response references) stay in `restclient-core`.
Alternatives: returning `Result<Document, Diagnostic>` (rejected: prompt.md §5.1 requires an AST plus diagnostics even for malformed source); embedding LSP `Diagnostic` types in `restclient-syntax` (rejected: would break crate purity/layering); panicking on impossible-looking spans (rejected: all offsets are clamped and every parse entry point is total).
Consequences: LSP/CLI can map codes and byte spans later through `LineIndex` (D-026); M2-T8 adds property/fuzz coverage beyond the deterministic 500-case smoke test. Header diagnostics currently stop scanning at the first blank line, preserving the body/header boundary chosen in D-030.
Verified (2026-11-27): 64 `restclient-syntax` unit tests pass, including fixture checks, directive/file-variable/multipart cases and deterministic arbitrary-byte sources whose diagnostic spans stay in bounds on UTF-8 boundaries; `cargo check`, `fmt --check`, clippy `-D warnings` and workspace tests are green.
Status: accepted.

## D-033 Cross-parser boundary agreement (M1-T7b, 2026-11-27, by OpenCode Agent)
Context: prompt.md §2 requires a test that tree-sitter and the hand-written Rust parser agree on request boundaries over the fixture corpus. The pinned grammar cannot parse method-less/custom requests as `request` nodes (D-017), so both sides use `###` separators as the boundary marker.
Decision: Capture the zero-based `@run` rows from `languages/http/runnables.scm` with tree-sitter-cli 0.25.10 and the pinned `rest-nvim/tree-sitter-http` grammar, commit them in `tests/fixtures/http/parser-boundaries.txt`, and add `crates/restclient-syntax/tests/request_boundaries.rs`. The test asserts that `split_blocks` block start rows and `parse_document_with_diagnostics` request start rows equal the tree-sitter-derived rows for `queries.http` and `variables.http`, and that neither fixture has syntax diagnostics. `docs/QA.md` §7 records the regeneration command.
Alternatives: invoking tree-sitter from Rust tests (rejected: requires an external binary/grammar checkout in CI and adds process I/O to tests); adding `tree-sitter` as a dev-dependency (rejected: new dependency and duplicated grammar source for a boundary-only check); comparing free-text request node spans (rejected: D-017 grammar gap).
Consequences: The golden file must be regenerated when the pinned grammar or `runnables.scm` changes. This verifies boundary agreement, not highlighting parity; the Rust parser remains the semantic source of truth.
Verified (2026-11-27): live `tree-sitter query` output was diffed against the golden rows (`queries.http 0 8 17 25 28`; `variables.http 0`) and `cargo test -p restclient-syntax --test request_boundaries` passed 1/1; clippy `-D warnings` clean.
Status: accepted.

## D-034 Add insta for parser snapshots (2026-11-27, by OpenCode Agent)
Context: M2-T8a needed stable regression snapshots for fixture ASTs and diagnostics without hand-writing brittle Debug comparisons.
Decision: Add `insta = "=1.49.0"` with `default-features = false` as a dev-dependency of `restclient-syntax` only. No runtime dependency is added and the parser crate remains pure. Snapshots live under `crates/restclient-syntax/tests/snapshots/` and cover both clean fixtures and one intentionally invalid fixture.
Alternatives: hand-written expected Debug strings (rejected: noisy and slow to update); committing JSON AST serialisation (rejected: requires new serde derives on public AST types); adding insta to `[workspace.dependencies]` (rejected: only one crate uses it).
Consequences: fixture changes require intentional snapshot review (`INSTA_UPDATE=always` only when generating/updating, never to hide regressions). `deny.toml` already allows Apache-2.0.
Verified (2026-11-27): `cargo info insta` reports 1.49.0, license Apache-2.0, rust-version 1.66.0; GitHub API shows `mitsuhiko/insta` is not archived and was pushed 2026-10-26. `cargo deny check` and `cargo audit` (1571 advisories, 106 locked crates) are green after adding the dev-dependency.
Status: accepted.

## D-035 Diagnostic output order (2026-11-27, by OpenCode Agent)
Context: The first fixture snapshot showed an `EmptyHeaderName` at byte 45 preceding an `UnclosedVariable` at byte 38, contradicting the wording in D-032 that implied strict source order.
Decision: Keep the current grouping by check (block structure, then templates, then request-wide checks) because each pass owns its diagnostics and changing order has no semantic effect. Public rustdoc now tells callers to sort by `Diagnostic::span` when they need source order. Snapshot files preserve the actual order.
Alternatives: re-sorting all diagnostics before returning (rejected: extra work in the parser and no LSP requirement); rewriting the append-only D-032 entry (rejected: repository convention is append-only decisions).
Consequences: LSP/CLI should sort by span before presenting diagnostics. No behaviour or API signature changes.
Verified (2026-11-27): `fixture_snapshots__diagnostics_http.snap` records the actual spans and order; the syntax test suite passes with the updated rustdoc.
Status: accepted.

## D-036 Add proptest for parser invariants (2026-11-27, by OpenCode Agent)
Context: M2-T8b needed generated-input coverage beyond the deterministic smoke test in M2-T7, specifically that parsing never panics and every emitted byte span is ordered, within the document and on a UTF-8 boundary.
Decision: Add `proptest = "=1.12.0"` as a dev-dependency of `restclient-syntax` with `default-features = false, features = ["std"]`. A targeted strategy builds strings from syntax-significant atoms (`#`, `###`, `@`, `=`, `:`, `{`, `}`, `\\`, newline, CRLF, whitespace, emoji and NUL), then checks `ParseResult`, structural lines and every AST span recursively.
Alternatives: expanding only the hand-written M2-T7 smoke test (rejected: poor shrinking and coverage); adding proptest to the workspace dependency list (rejected: only one crate uses it); enabling default fork/timeout features (rejected: unnecessary subprocesses and temp files for a pure parser).
Consequences: failing cases shrink to small inputs that can be added to unit tests. `proptest` 1.12.0 declares rust-version 1.88, matching the workspace MSRV.
Verified (2026-11-27): `cargo info proptest` reports 1.12.0, license `MIT OR Apache-2.0`, rust-version 1.88; GitHub API shows `proptest-rs/proptest` is not archived and was pushed 2026-10-10. Two 256-case properties pass; `cargo deny check` and `cargo audit` (1571 advisories, 117 locked crates) are green after the addition.
Status: accepted.

## D-037 Add cargo-fuzz target for parser robustness (2026-11-27, by OpenCode Agent)
Context: M2-T8c required a libFuzzer target for `restclient-syntax` and a 60-second smoke run. The parser is pure and takes `&str`, so the target must convert fuzzer bytes before parsing.
Decision: Add an independent `fuzz/` crate (its own `[workspace]`, gitignored lockfile and corpus) with one target, `parse_document`, that rejects invalid UTF-8, calls `parse_document_with_diagnostics`, and recursively asserts that every AST, line and diagnostic span is ordered, inside the source and on a UTF-8 boundary. Declare only `libfuzzer-sys = "=0.4.13"`; `arbitrary` is already a transitive dependency and raw `&[u8]` input makes a direct declaration unnecessary. Add `NCSA` to `deny.toml`'s permissive license allow-list because `libfuzzer-sys` is licensed `(MIT OR Apache-2.0) AND NCSA`. The fuzz crate declares `license = "MIT OR Apache-2.0"` and pins `restclient-syntax = "=0.1.0"` so `cargo deny --manifest-path fuzz/Cargo.toml check` passes.
Alternatives: adding fuzzing deps to the stable workspace (rejected: libFuzzer needs nightly sanitizer flags and a C++ toolchain, which would break the fast verification loop); a custom random-input binary (rejected: no coverage guidance or corpus shrinking); omitting the NCSA allow entry (rejected: it would make the fuzz crate fail `cargo deny`).
Consequences: The 60-second smoke runs only where nightly, cargo-fuzz and a C++ compiler exist (CI `fuzz-smoke` job). Regenerate the fuzz lockfile locally before running; it is intentionally untracked.
Verified (2026-11-27): `cargo info` reports libfuzzer-sys 0.4.13 (license `(MIT OR Apache-2.0) AND NCSA`) and arbitrary 1.5.0; GitHub APIs show `rust-fuzz/libfuzzer` (pushed 2026-06-04) and `rust-fuzz/arbitrary` (pushed 2026-10-06) are not archived. The target type-checks with `cargo check --manifest-path fuzz/Cargo.toml` when the `link_libfuzzer` default feature is temporarily disabled (no C++ compiler locally); `cargo deny --manifest-path fuzz/Cargo.toml check` and the full root verification suite are green.
Unverified locally: the 60-second nightly smoke itself — no `rustup`, nightly toolchain, `cargo-fuzz` or C++ compiler in this environment; the CI job will execute it.
Status: accepted.

## D-038 Add criterion benchmark for parser throughput (2026-11-27, by OpenCode Agent)
Context: M2-T9 required a reproducible benchmark against the stated budgets (1,000 lines < 1 ms; 10,000 lines < 15 ms) so later parser changes can be checked for >20% regressions.
Decision: Add `criterion = "=0.8.2"` as a dev-dependency of `restclient-syntax` with `default-features = false, features = ["cargo_bench_support"]` (no plotters or rayon) and a `parse_bench` bench target that generates 1k- and 10k-line documents with variables, headers and JSON bodies and times `parse_document_with_diagnostics`.
Alternatives: a `std::time::Instant` loop in a unit test (rejected: no statistics or warm-up); default criterion features (rejected: unnecessary plotting/rayon dependencies); committing generated 10k-line fixtures (rejected: large diff for a deterministic generator).
Consequences: benchmark numbers are machine-dependent; the committed baseline in `docs/QA.md` is a reference, not a hard CI assertion. A >20% regression still requires a DECISIONS entry.
Verified (2026-11-27): `cargo info criterion` reports 0.8.2, license `Apache-2.0 OR MIT`, rust-version 1.86 (below the workspace MSRV of 1.88); GitHub API shows `bheisler/criterion.rs` is not archived and was pushed 2026-04-23. `cargo deny check` (root and fuzz workspace) and `cargo audit` (1571 advisories, 150 locked crates) are green after the addition.
Status: accepted.

## D-039 Core value, error and secret primitives (2026-11-27, by OpenCode Agent)
Context: M3-T1 needed the shared vocabulary for the pure resolver: a resolved value type, typed failures for diagnostics and a single masking policy before any interpolation code exists.
Decision: `ResolvedValue` stores unmasked text plus a `Sensitivity` flag and exposes `masked()` for display. `MASK` is the uniform string `***`. Sensitivity is inferred from variable names containing `secret`, `token`, `password`, `key` or `authorization` (case-insensitive, per `prompt.md` §5.2); sensitive headers are matched by exact name (`Authorization`, `Proxy-Authorization`, `Cookie`, `Set-Cookie`, `X-Api-Key`, per §6.1). `ResolveError` is a `#[non_exhaustive]` `thiserror` enum with `Unresolved`, `Cycle`, `NotYetExecuted`, `Unknown`, `InvalidExpression` and `InvalidPath` variants. `thiserror` was already pinned in D-001, so no new dependency was added.
Alternatives: representing values as `serde_json::Value` (rejected: templates need text and JSONPath/XPath results can be scalars from XML); redacting only in the LSP (rejected: too easy to leak a secret through a future code path); plain `String` values with no sensitivity flag (rejected: cannot mask reliably at the point of display).
Consequences: masking is intentionally lossy, and any caller using `text()` for a secret must never log it. New error variants can be added without a breaking change, but callers need a wildcard arm.
Verified (2026-11-27): 9 unit tests cover name/header classification, masking and stable error messages; `cargo check`, `fmt --check`, clippy `-D warnings`, workspace tests, doc build, both `cargo deny check` invocations and `cargo audit` (1571 advisories, 152 locked crates) are green.
Status: accepted.

## D-040 Pure environment model and first-wins merge (2026-11-28, by OpenCode Agent)
Context: M3-T2 needed to represent settings/`.zed/restclient.env.json`/`.env` data and the `$shared`/active environment split without breaking the "core is pure" invariant.
Decision: `Environment` is a `BTreeMap<String, String>` with an explicit name; `merge_layers` takes layers in descending priority order and keeps the first value seen for each key; `EnvironmentSet` stores named environments, `$shared` and an active selection, with `lookup` checking active before shared. File loading and watchers stay in the LSP. `activate` returns the new `ResolveError::UnknownEnvironment` variant added to the non-exhaustive error enum (D-039).
Alternatives: passing `serde_json::Value` trees into core (rejected: couples pure logic to one file format); letting core read `.env` (rejected: violates the no-I/O invariant); last-wins merging (rejected: reverses the priority order documented in `prompt.md` §5.2).
Consequences: the LSP must order its layers before calling `merge_layers`; deterministic `BTreeMap` iteration makes completion lists and snapshots stable. Unknown active environments are a typed error rather than a silent fallback.
Verified (2026-11-28): 6 new unit tests cover insertion/replacement, first-wins conflicts, empty merge, activation errors, active→shared lookup and name ordering; 15 core tests pass in total; clippy `-D warnings` clean.
Status: accepted.

## D-041 On-demand file-variable resolution (2026-11-28, by OpenCode Agent)
Context: M3-T3 needed nested file variables, forward references, cycle detection and a guard against stack exhaustion while keeping `restclient-core` pure.
Decision: `Resolver` clones file-variable `Template`s from the parsed `Document` and resolves a name only when requested. A visited-name stack yields `ResolveError::Cycle { cycle }` with a human-readable chain; a 64-level limit yields `ResolveError::RecursionLimit`. Lookup order is file variables then `EnvironmentSet` (active before `$shared`). Sensitivity from a variable name propagates into values resolved through it.
Alternatives: topological preprocessing of all definitions (rejected: reports errors for unused variables and needs extra state); eager flattening at load time (rejected: breaks the simple on-demand model and duplicates parser templates); borrowing templates with a document lifetime (rejected: makes the resolver awkward for the LSP to own across edits).
Consequences: a cyclic definition is an error only when referenced; the LSP must explicitly resolve every file variable when producing diagnostics. Environment, system and request variables will be layered into the same `Resolver` in M3-T4/T5/T6.
Verified (2026-11-28): 9 new unit tests cover simple/nested/forward resolution, two-cycle and self-cycle chains, environment fallback with masking, sensitivity propagation, unresolved errors and the depth limit; 24 core tests pass; clippy `-D warnings` clean. An initial test expecting a variable named `token` to be public was corrected: name-based classification correctly marks it secret (D-039).
Status: accepted.

## D-042 System variables through injectable providers (2026-11-28, by OpenCode Agent)
Context: M3-T4 needed the P0 system variables (`$guid`, `$randomInt`, `$timestamp`, `$datetime`, `$localDatetime`, `$processEnv`, `$dotenv`) without letting `restclient-core` read a clock, an RNG or the process environment.
Decision: a `SystemProvider` trait supplies `unix_timestamp`, `local_offset_seconds`, `random_u64`, `process_env` and `dotenv`; `resolve_system` stays pure and formats values using Howard Hinnant's civil-date algorithm (no `chrono` dependency). `$processEnv` and `$dotenv` values are always `Sensitivity::Secret`. `DateTimeFormat` is `#[non_exhaustive]` with `rfc1123`/`iso8601`. Malformed expressions, missing env vars and unknown names produce typed `ResolveError`s. Integration into `Resolver` is deferred to M3-T6.
Alternatives: adding `chrono`/`uuid`/`rand` dependencies (rejected: unnecessary for a small pure formatter and would expand the dependency surface); reading `std::env` directly in core (rejected: violates the no-I/O invariant); using platform date APIs (rejected: non-deterministic and untestable).
Consequences: tests use a `FixedProvider` with epoch 0 and a fixed RNG seed, so all outputs are deterministic. Local datetimes are computed by adding the provider's offset to the supplied Unix time; RFC1123 uses `GMT` for UTC and numeric zones otherwise. A real provider must be implemented in the LSP/CLI.
Verified (2026-11-28): 9 new unit tests cover GUID layout, bounded random integers, timestamp offsets, UTC/local formatting, leap-year civil conversion, secret env/dotenv values and error cases; 33 core tests pass; clippy `-D warnings` clean.
Status: accepted.

## D-043 Bounded FIFO response store with immutable snapshots (2026-11-28, by OpenCode Agent)
Context: M3-T5a needed in-memory data behind request variables (`{{login.response.body...}}`) without any I/O, and a bounded history so the LSP cannot grow without limit.
Decision: `RequestSnapshot`, `ResponseSnapshot` and `HeaderSnapshot` are serde-serializable immutable values with private fields and accessors. `ResponseStore` keeps a `Vec<StoreEntry>` in insertion order, replaces in place on a repeated name, and evicts the oldest entry when `max_entries` is exceeded; `max_entries == 0` means unlimited and `Default` uses `DEFAULT_MAX_RESPONSES = 20`. Header lookup is case-insensitive. `serde` was already pinned in D-001, so no new crate was introduced.
Alternatives: `HashMap` (rejected: no insertion order for FIFO eviction); unbounded `Vec` (rejected: violates the memory budget); storing raw HTTP types from `restclient-http` (rejected: would invert the crate dependency direction and break purity).
Consequences: the LSP/CLI must create snapshots after each successful send and insert them under the request name. `NotYetExecuted` errors and path extraction are added in T5b/T5c; this task only defines storage.
Verified (2026-11-28): 5 new unit tests cover accessors/case-insensitive headers, insert/get/remove/clear, in-place replacement, FIFO eviction and the default limit; 38 core tests pass; clippy `-D warnings` clean.
Status: accepted.

## D-044 JSONPath extraction via pinned `serde_json_path` (2026-11-28, by OpenCode Agent)
Context: M3-T5b needed RFC 9535-style extraction for `{{login.response.body.$.token}}`; `prompt.md` §3.2 allows `serde_json_path` or an equivalent maintained crate.
Decision: pin `serde_json_path = "=0.7.2"` in the workspace and use `JsonPath::parse`/`JsonPath::query(...).all()`. Multiple matches are joined with commas; scalar strings are returned verbatim, numbers/bools use their JSON spelling and composites retain compact JSON. Paths are validated at parse time; invalid JSON bodies and invalid paths produce `ResolveError::InvalidPath`. Sensitivity is the strongest classification of the request name and the accessed header/JSONPath field, so `X-Token` and `$.token` are secret. `*` means the whole body.
Alternatives: `sxd-xpath` (rejected for JSON: XML-only and last published 2018); a hand-written JSONPath subset (rejected: easy to get array/filter semantics wrong); no validation until evaluation (rejected: late diagnostics).
Consequences: the core crate gains one maintained MIT dependency (plus its transitive crates) and remains pure; no I/O is introduced. XPath is deliberately deferred to M3-T5c. Verified facts (2026-11-28, crates.io API): `serde_json_path` 0.7.2 published 2025-02-03, MIT licensed, 2.88M downloads, not yanked. API was verified against docs.rs 0.7.2 and a compiling implementation.
Status: accepted.

## D-045 XPath extraction via pinned `xmloxide` (2026-11-28, by OpenCode Agent)
Context: M3-T5c needed `{{items.response.body.//item/@id}}` for XML bodies; `prompt.md` §3.2 allows `sxd-xpath` or an equivalent maintained crate, and `AGENTS.md` §4 requires a maintained dependency.
Decision: pin `xmloxide = "=0.6.0"` with `default-features = false` (drops the default `cli`/clap feature) and use `xpath::parser::parse` at parse time plus `xpath::evaluate` at resolution time. Body selectors beginning with `$` stay JSONPath and `*` stays the whole body; every other non-empty selector is XPath 1.0. Absolute paths (leading `/` or `//`) are evaluated from the document node, other expressions from the root element. Node-set matches are emitted in document order and joined with commas: element/text nodes contribute `Document::text_content`, attribute nodes their value; string/number/boolean results use XPath 1.0 string conversion. Invalid paths and malformed XML yield `ResolveError::InvalidPath { kind: "XPath", .. }`; sensitivity uses the same name/field classification as JSONPath, so `//token` is secret.
Alternatives: `sxd-xpath` 0.4.2 (named in the spec but last published 2018, rejected as unmaintained); a hand-written XPath subset over `roxmltree` (rejected: duplicates a parser/evaluator and still diverges from XPath semantics); deferring XPath to M4 (rejected: P0 in `prompt.md`).
Consequences: `restclient-core` gains one actively maintained MIT dependency plus small transitive crates (`encoding_rs`, `simdutf8`, `scopeguard`, `multiversion_no_op`) and stays pure — parsing is in-memory with no I/O. The WASM extension does not depend on core, so its binary size is unaffected. Parse-time validation also gives us the crate's 128-level expression nesting budget for hostile input.
Verified (2026-11-28, crates.io API/GitHub API/crate source): `xmloxide` 0.6.0 published 2026-11-20, MIT, rust-version 1.81, not yanked; `jonwiggins/xmloxide` is not archived and was pushed 2026-11-25; `sxd-xpath` 0.4.2 was last published 2018-10-31. `xpath::{evaluate, parser::parse, XPathNode, XPathValue}` and `Document::{parse_str, root, root_element, attributes, text_content}` were read from the 0.6.0 crate source. Four new unit tests cover attribute/element node sets, scalar functions, secret masking and typed errors; full workspace verification (fmt, clippy `-D warnings`, 48 core tests, doc-tests, `cargo doc`, both `deny check` runs, `audit` with 165 locked crates) is green.
Status: accepted.

## D-046 Unified resolver precedence and unresolved-variable policy (2026-11-28, by OpenCode Agent)
Context: M3-T6 needed to combine the separately built file-variable, environment, system-variable and request-variable pieces into one resolver, and to define how `prompt.md` §3.2's "unresolved variable blocks the request (configurable to warn-only)" maps to core.
Decision: `Resolver` now holds request-scoped prompt values, the `ResponseStore`, an optional `Arc<dyn SystemProvider + Send + Sync>` and an `UnresolvedPolicy`. Lookup order is prompt → request-variable-shaped expression → file variable → active environment → `$shared` → system variable. Request variables are placed before file variables because their syntax is distinctive and should not be shadowed accidentally; a prompt value can still override them. `UnresolvedPolicy::Error` is the default and maps to `unresolvedVariables: "block"`; `Warn` maps to `"warn"` and substitutes an empty string only for missing names during `resolve_template`. `Resolver::resolve` stays strict in both modes so diagnostics are unchanged; cycles, recursion limits, malformed paths and `NotYetExecuted` are hard errors under either policy. Sensitivity is carried by every layer: prompt values keep their caller-supplied classification, request variables use name/field classification, environments and file variables use name classification, and `$processEnv`/`$dotenv` remain secret.
Alternatives: passing the provider and store as arguments to every `resolve` call (rejected: no stable object for the LSP to own); making `SystemProvider` a supertrait with `Debug` (rejected: custom `Debug` for `Resolver` avoids forcing changes on implementers); treating warn mode as a plain `String` return everywhere (rejected: loses the diagnostics distinction); putting request variables after file variables (rejected: surprising shadowing of `{{login.response...}}`).
Consequences: the public API gains builder methods (`with_prompt`, `with_responses`, `with_system_provider`, `with_unresolved_policy`) without changing `new`, `from_document`, `resolve` or `resolve_template`. `restclient-core` remains pure: clock, RNG and environment values still arrive through the injected provider, and responses through the injected store. Prompt variables remain P1 UI work; core only stores caller-supplied values.
Verified (2026-11-28): six new resolver tests cover every precedence layer, prompt sensitivity propagation, lazy request-variable masking, `NotYetExecuted`, both unresolved policies and cycle errors under `Warn`; 54 core tests pass. fmt, clippy `-D warnings`, workspace tests, doc-tests and `cargo doc` are green; full suite including deny/audit is recorded in `docs/STATE.md`.
Status: accepted.

## D-047 Variable-interpolation fuzz target and resolver properties (2026-11-28, by OpenCode Agent)
Context: M3-T7 extended `prompt.md` §9.3/§9.4 coverage from parser robustness to variable interpolation, and the new fuzz crate dependency on `restclient-core` exposed a license gap that the root `deny check` had not reported.
Decision: `fuzz/` gains a `variable_interpolation` target whose first input byte selects one of three modes: (0) parse arbitrary UTF-8 as a template, validate variable spans and resolve under both `UnresolvedPolicy` values; (1) use the remaining bytes as a `JSONPath` selector against a fixed JSON response; (2) use them as an `XPath` selector against a fixed XML response. Invalid UTF-8 is skipped. Invariants are no panics, in-bounds UTF-8-boundary variable spans, values whose `masked()` agrees with their sensitivity, and non-empty typed errors. `restclient-core` gains a dev-only `proptest` pin (`=1.12.0`, already used by `restclient-syntax`) with 256 cases per property: arbitrary documents under both policies never leak `{{` unless the source contains an escape, functional dependency graphs always terminate in `Cycle`/`RecursionLimit`, sensitive environment names are masked, and public names display verbatim. `deny.toml` now explicitly allows `BSD-3-Clause` because `xmloxide` → `encoding_rs` declares `(Apache-2.0 OR MIT) AND BSD-3-Clause`.
Alternatives: feeding raw bytes straight into `resolve` (rejected: most inputs would stop at `Unresolved` and never exercise JSONPath/XPath); relying only on the parser fuzz target (rejected: it does not call the resolver); introducing a second fuzzing framework (rejected: CI already loops over every `fuzz/fuzz_targets/*.rs`); suppressing the license error with an exception (rejected: the license is permissive and belongs in the allow-list).
Consequences: CI's existing 60-second nightly fuzz loop now runs both targets without a workflow change. Locally there is no nightly toolchain, `cargo-fuzz` or C++ compiler, so the real smoke remains unverified here; the new target's Rust body was type-checked against a temporary local `libfuzzer-sys` macro stub and run over ten deterministic samples. `restclient-core` stays pure; `proptest` is dev-only and no new external crate version was introduced.
Verified (2026-11-28): four new proptests pass (256 cases each), bringing core to 58 tests. Full local suite is green: check, fmt, clippy `-D warnings`, workspace tests, doc-tests, `cargo doc`, root and fuzz `deny check`, `cargo audit` (165 locked crates). The fuzz target type-check and deterministic body run passed locally; the nightly 60-second smoke is CI-only.
Status: accepted.

## D-048 M4 HTTP/CLI dependency pins (2026-11-28, by OpenCode Agent)
Context: M4 adds an async HTTP executor and a CLI. `prompt.md` §5.3/§5.5 name reqwest with rustls, a mockable `Transport`, a cookie jar under our control, and clap-style subcommands. All versions and features were verified against crates.io and the reqwest 0.13.5 `Cargo.toml` before pinning.
Decision: pin `reqwest = 0.13.5` with `default-features = false` and features `rustls-no-provider`, `gzip`, `brotli`, `deflate`, `stream`, `http2`, `charset`; no `native-tls`/OpenSSL and no `system-proxy` (proxy policy is implemented explicitly so `excludeHostsForProxy` can be honoured). Pair it with `rustls = 0.23.46` (`ring`, `tls12`, `std`), installing `rustls::crypto::ring::default_provider()` once before building any Client. Also pin `async-trait 0.1.92` (async trait seam), `base64 0.23.1` (Basic auth), `cookie_store 0.22.1` (jar semantics under our control), `http 1.5.0` and `url 2.5.9` (typed headers/URLs), `clap 4.6.10` with `derive`/`env` (CLI), `futures-util 0.3.34` (response streaming), `percent-encoding 2.3.2` (form encoding), and extend pinned `tokio` with `fs`, `io-util`, `net`. Dev-dependencies add `wiremock 0.6.5` and the already-pinned `insta 1.49.0`. `deny.toml` now allows ISC because `ring` is `Apache-2.0 AND ISC`.
Alternatives: reqwest's default `rustls` feature (rejected: it selects aws-lc-rs, which needs CMake and a C++ compiler unavailable locally and complicates cross-compilation); reqwest's built-in `cookies` feature (rejected: spec requires jar semantics under our control); `hyper`/`hyper-rustls` alone (rejected: needless reimplementation of redirects, decompression and proxy); unpinned semver ranges (rejected by existing reproducibility rule).
Consequences: the workspace gains pure-Rust TLS and decompression support; the extension crate remains untouched and still small because it does not depend on `restclient-http`. MSRVs of all pinned crates are <= our declared 1.88 (`cookie_store` is exactly 1.88). A process-wide rustls provider is installed lazily and failure to install is ignored (another crate may have installed one first).
Verified (2026-11-28, crates.io API + reqwest 0.13.5 Cargo.toml): versions, licences and MSRVs checked before pinning; reqwest feature graph confirms `rustls-no-provider` exists and `rustls` maps to `__rustls-aws-lc-rs`. `cookie_store` source confirms `CookieStore::{new, parse, matches, iter_unexpired, clear, save_json, load_json}` APIs. Local compilers: `cc`/`gcc` present, no `c++`/`clang`/`cmake`, reinforcing the `ring` choice.
Status: accepted.

## D-049 Streaming chunk type and gzip test helper (2026-11-28, by OpenCode Agent)
Context: M4-T4 implements the real transport. `reqwest::Response::bytes_stream()` yields `bytes::Bytes`, so the body-reading helper needs a concrete item type; the wiremock compression test needs to produce a gzip payload locally.
Decision: add `bytes = "=1.12.2"` as a normal workspace dependency (MIT, rust-version 1.57, tokio-rs/bytes) for the `Bytes` stream item, and `flate2 = "=1.1.11"` as a dev-only dependency (MIT OR Apache-2.0, rust-version 1.67, rust-lang/flate2-rs) to gzip a fixed test body. Neither changes the WASM extension dependency graph. Both licences are already in `deny.toml`'s allow-list.
Alternatives: using `Vec<u8>` via `.bytes()` (rejected: it buffers the whole body and defeats the streaming cap); hand-rolling gzip bytes in the test (rejected: unreadable and brittle); adding compression libraries as normal dependencies (rejected: reqwest already does decompression at runtime, only the test needs an encoder).
Consequences: the root lockfile gains `bytes` and `flate2` as direct entries (both were already transitive via reqwest/wiremock). `RawResponse.url` is taken from `response.url()` so it reports the final URL after redirects, verified by the redirect integration test.
Verified (2026-11-28): `cargo info bytes@1.12.2` and `cargo info flate2@1.1.11` report the versions, licences, MSRVs and repositories above. All 11 wiremock integration tests pass; check, fmt, clippy `-D warnings`, workspace tests, doc-tests, `cargo doc`, root + fuzz `deny check` and `cargo audit` (271 locked crates) are green.
Status: accepted.

## D-050 Request preparation with injectable file access (2026-11-28, by OpenCode Agent)
Context: M4-T5 had to turn a parsed `RequestBlock` into a sendable `PreparedRequest` without breaking the pure-core invariant or making file-include security untestable. `restclient-core` already owns variable resolution; `restclient-http` owns I/O and the transport.
Decision: add `restclient_http::RequestPreparer`, which takes a `Resolver`, an injected workspace root and an `Arc<dyn FileReader>`. `prepare` resolves the URL, headers and every body variant through `Resolver::resolve_template`; unresolved names become `PrepareError::Resolve { start, end, error }` using the variable's byte span, while `UnresolvedPolicy::Warn` still substitutes empty text. `Authorization: Basic user:pass` and `Basic user pass` are encoded once; other schemes, including Bearer, pass through. Form fields are percent-encoded with the unreserved set left literal; multipart bodies are emitted with CRLF line endings and resolved part headers/bodies. File includes are canonicalized via `FileReader::canonicalize` and confined to the canonicalized workspace root; every normal path component is checked with `is_symlink`, so symlinks are rejected even when the textual path stays inside the root. `<@` decodes UTF-8 or `latin1` before interpolation. `PreparedSend` carries the request plus directive-adjusted `SendOptions` (`# @no-redirect`, `# @no-cookie-jar`). The documented `allowExternalFiles` opt-in is not wired yet, so escapes are always rejected.
Alternatives: adding file reads to `restclient-core` (rejected: violates the no-I/O invariant); preparing inside `ReqwestTransport` (rejected: couples preparation to one transport and hides it from tests); trusting lexical `..` checks without canonicalization (rejected: symlink escapes); letting reqwest encode form bodies (rejected: inconsistent with resolved field templates and snapshot stability); hard-coding `std::fs` (rejected: workspace escape and symlink tests would need real fixtures with platform-specific setup).
Consequences: `restclient-http` gains a local dependency on `restclient-syntax` for AST types and uses the already-pinned `base64`/`percent-encoding`; neither pure crate gains I/O. Callers pass the containing `.http` file's directory (or workspace root) as the injected root. Future LSP/CLI callers must supply their own `FileReader` only for tests; production uses `FsFileReader`.
Verified (2026-11-28): 13 new unit tests cover interpolation, Basic/Bearer, form encoding, CRLF multipart, directive overrides, named requests, typed spans, warn policy, malformed URLs/credentials, raw/`<@`/`<@latin1` includes, workspace escape, symlink rejection and unsupported encodings. HTTP unit tests rose from 18 to 31; full workspace check, fmt, clippy `-D warnings`, tests, doc-tests, docs, root + fuzz `deny check` and `cargo audit` (271 locked crates) are green.
Status: accepted.

## D-051 Response formatting and safe `.httpresp` output (2026-11-28, by OpenCode Agent)
Context: M4-T6 needed terminal formats for the CLI and a `.httpresp` document format for the future LSP, without leaking secrets or dumping binary bodies into text files. `prompt.md` §4 fixes the status line, duration/size/request comment, headers and pretty body layout.
Decision: implement formatting in `restclient-http` as `ResponseFormat` (`pretty`, `raw`, `json`) with `format_response`, `format_response_with_name` and `format_httpresp`. Pretty/httpresp output follows §4 exactly and redacts headers through `restclient_core::redact_header_value`; JSON content-type bodies are pretty-printed when valid JSON. Structured JSON output contains status, URL, timing, size, truncation, redacted headers and the body (parsed JSON when applicable). Raw output returns text bytes verbatim. Bodies with image magic bytes (PNG/JPEG/GIF/WebP/BMP), NUL bytes, excessive ASCII control bytes or invalid UTF-8 are summarized instead of emitted; truncated bodies gain an explicit notice. `RawResponse` gains a constructor and builders so CLI/LSP/tests do not need struct literals on a `#[non_exhaustive]` type.
Alternatives: putting formatting in `restclient-lsp` (rejected: the CLI and future cURL/LSP code need the same rules); writing raw body bytes into `.httpresp` (rejected: binary dumps and secret leakage); parsing every body as JSON before display (rejected: false positives and loss of original text); adding an image decoder (rejected: summary is sufficient and avoids new dependencies).
Consequences: `restclient-http` gains the already-pinned `serde_json` dependency; pure crates remain pure. CLI and LSP only choose a format and output target. The redaction is name-based and matches the existing core matcher; variable-derived secrets embedded in URLs/bodies are not reclassified here because `PreparedRequest` stores resolved strings, so callers must avoid logging requests themselves.
Verified (2026-11-28): 3 unit tests cover format parsing, human sizes and binary detection; 5 integration tests and 4 insta snapshots cover pretty JSON, raw, structured JSON and binary/httpresp output, including explicit assertions that `Authorization`, `Cookie` and `Set-Cookie` values never appear. HTTP tests rose to 34 unit + 16 integration; full check, fmt, clippy `-D warnings`, workspace tests, doc-tests, docs, root + fuzz `deny check` and `cargo audit` (271 locked crates) are green.
Status: accepted.

## D-052 Deterministic copy-as-cURL with structural redaction (2026-11-28, by OpenCode Agent)
Context: M4-T7 needed a pasteable cURL command for the CLI and future LSP code lenses, generated from the already-resolved `PreparedRequest` without re-running variable resolution or leaking secrets.
Decision: add `restclient_http::to_curl(&PreparedRequest)`. The command always includes the method and quoted URL, keeps header source order, uses `--data-binary` for bodies, and joins lines with ` \\\n` continuations. Shell single quotes are escaped as `'\\''`; non-text bodies use Bash/Zsh `$'...'` with `\xHH` byte escapes. Redaction uses core rules for sensitive headers, masks URL passwords and query parameters whose names contain sensitive patterns, and recursively masks sensitive JSON object fields plus `application/x-www-form-urlencoded` fields. No new dependency is needed: `url` and `serde_json` are already pinned.
Alternatives: delegating to an external cURL library (rejected: new dependency and non-deterministic quoting); emitting only a summary (rejected: defeats copy-as-cURL); trusting resolved strings to be secret-free (rejected: D-046 loses sensitivity metadata when interpolating into `PreparedRequest`); reparsing multipart bodies (rejected: boundary/part content rewriting would change the request).
Consequences: CLI and LSP share one library function instead of duplicating quoting rules. Redaction is structural, not value-based: opaque bodies and multipart contents cannot be reclassified, so callers must not log raw requests. `Url` canonicalizes query pairs (spaces become `+`), which snapshots lock as the stable output.
Verified (2026-11-28): 1 unit test covers shell quote escaping; 3 integration tests and 4 insta snapshots cover GET with URL credentials/query secret, JSON POST with Cookie and JSON token, form fields and binary bytes. Tests assert secret values are absent and repeated generation is identical. HTTP tests rose to 35 unit + 19 integration; full check, fmt, clippy `-D warnings`, workspace tests, doc-tests, docs, root + fuzz `deny check` and `cargo audit` (271 locked crates) are green.
Status: accepted.

## D-053 CLI commands, exit codes and environment loading (2026-11-28, by OpenCode Agent)
Context: M4-T8 needed a `clap` CLI for Zed tasks and CI. `prompt.md` §5.5 fixes the four commands and flags; §5.2 fixes environment precedence. `ZED_ROW` is 1-based, and the CLI must not leak secrets into logs or response files.
Decision: implement the CLI as four cohesive modules (`cli`, `settings`, `runtime`, `commands`) behind a thin `main`. Commands return `ExitCode` values instead of calling `process::exit`, so `main` owns termination and tests can call commands directly. Exit codes are 0 success, 1 runtime/selection/preparation/transport error, 2 clap usage error, 3 error-severity diagnostics, 4 `--fail-on-http-error` match. `--line N` is 1-based and maps through `LineIndex::line_byte_range` to a request block, so `["send", "$ZED_FILE", "--line", "$ZED_ROW"]` works unchanged. `--name` selects `# @name`, `--all` sends in document order; `--output PATH` writes one response to a file or, with `--all`, zero-padded `<index>-<name>.httpresp` files into a directory. `--no-color` is accepted but CLI output is plain text, so no colour is ever emitted. Environments are merged in the §5.2 order (Zed settings → `.zed/restclient.env.json` → `.env`), with first-layer-wins per variable; dotenv values live in `$shared`, and `--env` overrides `activeEnvironment`. `CliSystemProvider` supplies clock/RNG/process-env/dotenv to the pure resolver; local datetimes format in UTC because no timezone dependency is pinned. Diagnostics print to stderr; response output goes to stdout or `--output`.
Alternatives: calling `process::exit` inside each command (rejected: untestable); treating `--line` as zero-based (rejected: breaks direct `$ZED_ROW` pass-through); adding `dotenvy`/`chrono` dependencies (rejected: simple formats cover P0 and avoid new dependencies); colouring pretty output (rejected: would make `.httpresp` files and snapshots noisy).
Consequences: the CLI reuses all existing HTTP crates without business-logic duplication. Settings parsing is pure and unit tested. Unknown `activeEnvironment` names are reported as typed `ResolveError`s. Response files contain redacted headers from the shared formatter; the CLI never logs raw `PreparedRequest` debug output.
Verified (2026-11-28): 19 CLI unit tests cover argv parsing/conflicts/flags, exit codes, settings JSON and env JSON shapes, dotenv parsing, merge precedence, system provider behaviour and line/name/all selection. Manual smoke against `python3 -m http.server` confirmed `check`, `envs`, `curl`, `send --line`, `--name`, `--output`, `--all` directory output and exit codes 3/4. Full workspace check, fmt, clippy `-D warnings`, tests, doc-tests, docs, root + fuzz `deny check` and `cargo audit` (271 locked crates) are green.
Status: accepted.

## D-054 LSP stack and in-memory transcript harness (2026-11-28, by OpenCode Agent)
Context: M5 needed a protocol stack for the native language server and a way to test scripted LSP transcripts without depending on Zed. The workspace already pinned `tower-lsp-server = "=0.23.0"` in M0 (D-001), while `prompt.md` §5.4 left the final choice open between that maintained fork and `lsp-server` + `lsp-types`.
Decision: keep `tower-lsp-server = "=0.23.0"` with its default `runtime-tokio` feature and its re-exported `tower_lsp_server::ls_types` types. No new unpinned dependency is introduced: `restclient-lsp` uses already-pinned `tokio`, `tracing`, `tracing-subscriber`, `anyhow`, `serde_json` and the two local crates. `base_capabilities()` advertises only M5 features (incremental sync, document symbols, folding); commands, completion, hover and code actions are added with their own milestones. Transcript tests use `LspService::new`, `Server::new`, `tokio::io::duplex` and `tokio::io::split` to drive the real server in-process. The crate's `LanguageServerCodec` is private, so tests frame `Content-Length: N\r\n\r\n{json}` themselves and assert exact golden JSON messages.
Alternatives: `lsp-server` + `lsp-types` (rejected: would replace an already verified pin and require a separate JSON-RPC loop); `tower-lsp` 0.20 (rejected: older unmaintained line); `tower-lsp-server` 0.24.0-rc.1 (rejected: prerelease); spawning the binary for every transcript (rejected: slower and less deterministic than in-process); using a clipboard/UI dependency (deferred to M6/M8).
Consequences: cargo resolves `ls-types v0.0.6` through tower-lsp-server's `^0.0` requirement; all protocol structs used by M5 compile against that resolved version. The LSP crate is now a library plus binary so integration tests can construct the backend directly. `stdout` remains protocol-only; all diagnostics use `tracing` to stderr. M5-T2 verified that the resolved `InitializeResult` requires the `offset_encoding` field because tower-lsp-server enables the `proposed` feature in `ls-types`; the server sets it to `None`, which is the LSP default of UTF-16 and matches [`LineIndex`](../crates/restclient-syntax/src/position.rs).
Verified (2026-11-28): `https://docs.rs/tower-lsp-server/0.23.0/tower_lsp_server/` documents `LspService::new`, `Server::new`, `ClientSocket` and `LanguageServer`; `cargo info tower-lsp-server@0.23.0` reports MIT OR Apache-2.0, rust-version 1.85, default `runtime-tokio`; `cargo tree -p restclient-lsp` resolves `tower-lsp-server v0.23.0` → `ls-types v0.0.6`; `cargo info ls-types@0.0.6` reports MIT. A spike test constructs `LspService`, connects it to a `tokio::io::duplex` server, constructs base capabilities with `TextDocumentSyncCapability`, `OneOf` and `FoldingRangeProviderCapability`, and passes. Full workspace check, fmt, clippy `-D warnings`, tests, `deny check` and `audit` (300 locked crates, no vulnerabilities) are green.
Status: accepted.

## D-055 M5 diagnostics scope and redaction (2026-11-28, by OpenCode Agent)
Context: M5 needed syntax and variable diagnostics without the settings loader, environment files or response store that arrive in later milestones. Emitting `unresolved variable` for `{{$guid}}` or for a saved `{{request.response...}}` value would be false-positive noise, and echoing variable expressions or header values into messages risks leaking secrets.
Decision: `compute_diagnostics` parses with `parse_document_with_diagnostics`, builds a strict `Resolver` from an empty `EnvironmentSet`, and skips system expressions (`is_system_expression`) and `ResolveError::NotYetExecuted` cases. All other resolver failures use fixed, value-free messages and stable string codes. Syntax codes reuse `DiagnosticCode::as_str()`. Publishing is coalesced by a single worker task with a 150 ms debounce; close events win over pending changes, stale versions are dropped, and `didClose` publishes an empty list.
Alternatives: load environments in M5 (rejected: settings work belongs to later milestones and would need I/O in the LSP); report saved-request variables as errors (rejected: they are expected before execution); include `ResolveError`'s formatted text (rejected: it embeds expressions and path details that may contain sensitive names).
Consequences: a variable defined only in a future settings/environment file is reported as unresolved until that loader is wired; this is documented as a known M5 limitation. Diagnostics are advisory warnings and never block editing or sending.
Verified (2026-11-28): unit tests lock syntax codes/ranges, UTF-16 emoji offsets, absence of a secret literal in every diagnostic message, stale-version suppression, batching/close precedence, and no diagnostics for saved-request expressions. A transcript test publishes `unresolved-variable` after `didOpen` and clears diagnostics after `didClose`. Full workspace check/fmt/clippy/tests/deny/audit green.
Status: accepted.

## D-056 Malformed LSP frames and transcript scope (2026-11-28, by OpenCode Agent)
Context: M5-T7 needed to verify malformed-message tolerance. tower-lsp-server 0.23.0's `Server::serve` replies with a JSON-RPC `-32700` parse error on a bad body, but its `tokio_util::codec::FramedRead` returns `None` after a decode error (documented in tokio-util's state machine), so the serve loop exits cleanly immediately afterwards. A valid JSON request with an unknown method, by contrast, gets `-32601` and the server keeps serving.
Decision: test both paths explicitly. The malformed-frame transcript asserts a `-32700` response and a clean, non-panicking task exit; the unknown-method transcript asserts continued service for a later valid request. No parser or protocol code was changed to work around the upstream behavior: keeping the session alive after a bad frame would require replacing tower-lsp-server's transport, which is out of scope.
Alternatives: assert continued serving after malformed JSON (rejected: impossible without forking the pinned transport); silently skip malformed frames (rejected: would hide client bugs and diverge from JSON-RPC's parse-error response).
Consequences: a client that sends an invalid frame must reconnect. This is consistent with the LSP requirement that malformed input must not panic or write non-protocol bytes to stdout.
Verified (2026-11-28): `tests/malformed.rs` covers both paths; `tests/stdout.rs` spawns the real binary and asserts stderr logs (`initializing`/`shutting down`) and that stdout contains only framed initialize/shutdown responses with no trailing bytes. Full workspace check/fmt/clippy/tests/deny/audit green.
Status: accepted.

## D-057 LSP settings fetch, refresh and value safety (2026-11-28, by OpenCode Agent)
Context: M6-T1 needed typed settings for all `prompt.md` §5.4 keys, a workspace root from `initialize`, and environments derived without blocking the LSP message loop. `settings.json` values are secrets (tokens, headers), so careless logging would leak them. The workspace already pins `serde` and `thiserror`; the LSP crate previously used only `serde_json`.
Decision: request section `restclient` via `workspace/configuration` only when the client advertises `workspace.configuration`, and do it in a `tokio::spawn` task so a slow client cannot stall requests. `SettingsStore` holds settings, a precomputed `EnvironmentSet` and the workspace root behind a `tokio::sync::RwLock`; `replace()` rebuilds environments before taking the write lock. A failed fetch logs a fixed warning to stderr and keeps the previous/default settings. Settings are fully replaced on refresh rather than merged, so removed keys do not linger. Missing or unrecognised configuration values use defaults; scalar numbers and booleans in environment/header maps are coerced to strings. `Settings` has a hand-written `Debug` that masks every value, including headers and environment variables. `serde` and `thiserror` are added to `restclient-lsp` from the existing workspace pins (no new versions or licenses).
Alternatives: await configuration inside `initialize` (rejected: can deadlock with clients that answer only after initialization and blocks the loop); send the request unconditionally (rejected: would break clients that do not implement it, including the M5 test harness); derive `Debug` (rejected: would print tokens); log the active environment name on failure (rejected: unnecessary detail).
Consequences: clients without `workspace.configuration` keep defaults and can still set variables from `.http` file declarations. M6-T3 reuses this same background fetch for `workspace/didChangeConfiguration`.
Verified (2026-11-28): `tests/settings_tests.rs` covers all defaults, the full camelCase object, Zed's nested shape, configuration arrays, scalar coercion, type errors, shared/active environment resolution, secret-safe `Debug` output and store replacement. `tests/settings_fetch.rs` proves that `workspace/configuration` is issued once for capable clients, carries section `restclient`, and that an unrelated `documentSymbol` request is answered while the configuration response is still pending; clients without the capability are never queried. Full workspace check/fmt/clippy `-D warnings`/tests/`deny check`/`audit` green.
Status: accepted.

## D-058 Off-loop execution service and value-free errors (2026-11-28, by OpenCode Agent)
Context: M6-T2 needed a reusable LSP execution seam that prepares requests, sends through the `Transport` trait, supports cancellation by id, caches recent responses and reports failures without leaking request values into logs or notifications.
Decision: `ExecutionService` takes an injected `SharedTransport` and a `RequestPreparer`; it does not own a runtime task. LSP handlers spawn `send()` so the message loop is never blocked. A `CancellationToken` is registered per caller id before preparation and removed on every completion path; `cancel(id)` triggers it and returns `NotRunning` for unknown ids. Completed records live in a bounded `VecDeque` (default 20, zero normalised to 1). `ExecutionError` carries only stable preparation codes and `SendErrorKind`, never the underlying `Display` text (which can include URLs, paths and headers). `ExecutionRecord` has a hand-written `Debug` with status/size/timing only. `restclient-http` and `tokio-util` are added to the LSP crate's dependencies and `async-trait` to its dev-dependencies; all three are already pinned in the workspace and require no new versions or licenses.
Alternatives: constructing `ReqwestTransport` inside the service (rejected: would make tests hit the network); embedding `SendError` in the public error (rejected: leaks values); relying on the CLI's loader (rejected: would duplicate LSP state and block on files); unbounded cache (rejected: violates the LSP memory budget).
Consequences: the native transport, settings-to-`SendOptions` mapping and `didChangeConfiguration` refresh remain M6-T3; command dispatch and presenters build on this service in later tasks. Cancellation is cooperative: a transport that ignores its token will still finish, but the returned kind is `Cancelled` only when the transport honours it.
Verified (2026-11-28): `tests/execution.rs` covers interpolation, response recording, secret-safe `Debug`, typed prepare/transport errors, cooperative cancellation, duplicate ids and FIFO eviction with a scripted `MockTransport` plus a deliberately slow test transport; no network is used. Full workspace check/fmt/clippy `-D warnings`/tests/`deny check`/`audit` green.
Status: superseded by D-059 (preparer lifetime only; the error and cache design still stands).

## D-059 Native LSP transport, per-send resolver and capability-gated refresh (2026-11-28, by OpenCode Agent)
Context: M6-T3 had to connect the M6-T2 execution seam to the native HTTP stack and the typed M6-T1 settings without letting a configuration change stall the LSP loop. A preparer built once at server startup would capture stale document variables and stale settings, so its lifetime had to change before commands were wired in M6-T5.
Decision: `Backend::new` constructs `ReqwestTransport`; `Backend::with_transport` injects a `SharedTransport` for transcript tests. `ExecutionService` no longer stores a preparer: `send(id, &RequestPreparer, &RequestBlock)` takes one per invocation, and `Backend::preparer_for` rebuilds it from the current document snapshot, settings and workspace root. `Settings::send_options` maps `followRedirect`, `timeoutMs`, `defaultHeaders`, `proxy`, `excludeHostsForProxy`, `rememberCookies`, `maxBodyBytes` and `rejectUnauthorized` into `SendOptions`. New `runtime.rs` supplies `NativeSystemProvider` (clock, RNG, process env, dotenv) behind core's existing `SystemProvider` trait and merges `.zed/restclient.env.json` plus `.env` beneath Zed settings; dotenv values are exposed both as `$shared` variables and through `$dotenv NAME`. `local_offset_seconds` is currently UTC because no timezone dependency is pinned; this affects only `$localDatetime` formatting and is noted in HANDOFF.md. `workspace/didChangeConfiguration` replaces settings in a spawned task when the payload has a recognised `restclient` section; otherwise it re-fetches through D-057 only if `initialize` recorded `workspace.configuration` support. No dependencies were added: `reqwest`, `tokio`, `serde_json` and `restclient-http` were already pinned in the workspace.
Alternatives: keeping a single startup preparer (rejected: stale variables/settings); constructing `ReqwestTransport` inside `ExecutionService` (rejected: transcript tests would need network); blocking on `workspace/configuration` for every notification (rejected: can deadlock clients and repeats D-057's mistake); storing raw environment values in `tracing` output (rejected: secrets).
Consequences: M6-T4/T5 handlers must call `preparer_for` before `send`. Diagnostics still use an empty environment set; changing that remains a later task so M6-T3 does not alter M5 diagnostic behavior. Clients without configuration capability can still push inline settings via `didChangeConfiguration`, but are never asked for them.
Verified (2026-11-28): `tests/settings_tests.rs` (12 tests) locks the `SendOptions` mapping, defaults and capability state; `tests/runtime.rs` (2 tests) locks settings-over-file precedence, dotenv sharing and resolver use of loaded environments plus `$dotenv`; a new resolver unit test proves file variables interpolate through the native provider. `tests/settings_fetch.rs` (4 transcripts) proves inline refresh is off-loop and that unknown payloads only re-fetch for capable clients, answering both outstanding configuration requests. Full workspace check/fmt/clippy `-D warnings`/tests/`deny check`/`audit` green (300 locked crates, no vulnerabilities).
Status: accepted.

## D-060 Code lens and command capability contract (2026-11-28, by OpenCode Agent)
Context: M6-T4 needed the LSP to advertise only commands that would have handlers, and to give every request four lenses whose arguments the M6-T5 dispatcher could consume without guessing. Lens ranges must obey the project's UTF-16 rule, and lens titles/arguments must not echo variable values from the document.
Decision: `commands.rs` owns the stable ids `restclient.send`, `restclient.sendAll`, `restclient.cancel`, `restclient.copyAsCurl` and `restclient.openLastResponse`; `M6_COMMANDS` advertises exactly those five. Environment switching, cookie/history clearing stay unadvertised until M8. `code_lens.rs` emits four lenses per parsed request in source order: Send `{uri, requestIndex}`, Copy as cURL `{uri, line}` with a 1-based line, Cancel `{id}` and Open Last Response `{uri, requestIndex}`. `request_id(uri, index)` is deterministic (`<uri>#<index>`) so a pre-send lens can cancel the later in-flight token and carries no request values. Every lens uses the request method/target byte span converted through `DocumentSnapshot`/`LineIndex`; titles are fixed strings and `data` is unused because `resolveProvider` is false.
Alternatives: using `codeLens/resolve` to build commands lazily (rejected: extra round trips with no dynamic data); passing the raw request text as arguments (rejected: leaks secrets and duplicates parser state); advertising M8 commands early (rejected: clients would show actions that return method-not-found).
Consequences: M6-T5 must accept the exact argument shapes above and map `requestIndex` to a request block via `DocumentStore`. The 1-based `line` matches Zed's `$ZED_ROW` convention.
Verified (2026-11-28): 4 unit tests cover command order, typed arguments, deterministic cancel ids and UTF-16 emoji ranges with no secret values; `tests/code_lens.rs` verifies the full in-process transcript response, and `tests/initialize.rs` locks advertised capabilities. Full workspace check/fmt/clippy `-D warnings`/tests/`deny check`/`audit` green.
Status: accepted.
