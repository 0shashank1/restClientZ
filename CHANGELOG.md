# Changelog

All notable changes to this project are documented in this file.
The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added (M0 - scaffold & verified facts)

- Cargo workspace with five crates (`restclient-syntax`, `-core`, `-http`, `-lsp`, `-cli`) and a WASM extension root package.
- Pinned Rust toolchain (1.100.0 + `wasm32-wasip2`), MSRV 1.88, shared lints, rustfmt/clippy configuration.
- Zed extension manifest and a minimal `zed::Extension` implementation that locates `restclient-lsp`.
- MIT/Apache-2.0 licenses, `deny.toml`, README skeleton and `.gitignore`.
- CI workflows: fmt/clippy, cross-OS tests, MSRV, wasm build, docs, fuzz smoke, coverage, scheduled audit/deny.
- `docs/DECISIONS.md` answers to all six Zed API questions from `prompt.md` §13.

### Added (user documentation)
- `docs/SYNTAX.md`: full request syntax, variables, directives, auth and differences from VS Code REST Client.
- `docs/SETTINGS.md`: every user-visible setting with defaults, tasks and verified keybinding syntax.
- `docs/SECURITY.md`: threat model, redaction, file inclusion, TLS, storage and vulnerability reporting.
- `docs/QA.md`: manual QA checklist across macOS, Linux and Windows.
- `README.md`: step-by-step install/configure/send/response/CLI guide with milestone availability.

### Added (M1 - language support)
- Language `HTTP (REST Client)` for `.http`/`.rest` with highlights, outline and runnable ▶ on `###` separators.
- JSON/XML/GraphQL highlighting injected into request bodies from `Content-Type` (plus `X-Request-Type` for GraphQL).
- `{{variable}}` bracket matching, outdent-only indentation and language-scoped snippets (`get`, `postjson`, `multipart`, `bearer`, `basic`, `var`, `name`).
- Language `HTTP Response (REST Client)` for `.httpresp` files: status/header highlighting and JSON/HTML/XML body injections, with sniffing when `Content-Type` is absent.
- Two tree-sitter grammars pinned to exact revisions; all queries have reproducible regression commands in `docs/QA.md`.

### Verified in M0

- `cargo check --workspace --all-targets`, `cargo test --workspace`, `cargo doc --workspace --no-deps` clean.
- `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets -- -D warnings` clean.
- `cargo deny check`: `advisories ok, bans ok, licenses ok, sources ok` (two duplicate-version warnings).
- WASM build not verified locally: `wasm32-wasip2` target is not installed; CI job added.

### Added (M2 - parser)
- `restclient-syntax` now exposes byte `Span`, LSP `Position` and `LineIndex` for UTF-16 conversion, with emoji/CRLF-safe clamping (D-026).
- AST types for documents, file variables, requests, headers, templates and bodies, each carrying byte spans (D-027).
- Internal line lexer and `###` block splitter recognising comments, directives and separator titles with byte spans (D-028).
- Request-line parsing with optional/implicit methods, custom verbs, versions and multi-line URL continuations (D-029).
- Header and body parsing for raw, form, file-include and multipart requests, with a composed request-block parser (D-030).
- File-variable parsing, `\{{` escaping and a source-order `parse_document` API (D-031).
- Byte-span syntax diagnostics with stable codes and a total `parse_document_with_diagnostics` entry point (D-032).
- Cross-parser boundary regression: tree-sitter `###` rows and Rust request spans agree over the fixture corpus (D-033).
- `insta` snapshots for fixture ASTs and diagnostics, including an invalid-syntax fixture (D-034/D-035).
- `proptest` invariants for panic-free parsing and in-bounds UTF-8 spans across generated inputs (D-036).
- `cargo-fuzz` `parse_document` target with recursive span assertions (D-037); CI fuzz job now has a target to exercise.
- Criterion 1k/10k-line parser benchmarks with recorded baselines (D-038).

### Added (M3 - core variables)
- Pure core primitives: sensitivity-aware `ResolvedValue`, header/value masking and typed `ResolveError` values (D-039).
- Pure `Environment`/`EnvironmentSet` model with first-wins precedence merging; file loading remains in the LSP (D-040).
- On-demand file-variable resolution with nested templates, forward references, cycle chains and a depth limit (D-041).
- Pure system-variable resolution (`$guid`, `$randomInt`, `$timestamp`, `rfc1123`/`iso8601` dates, `$processEnv`, `$dotenv`) via injectable providers (D-042).
- Immutable request/response snapshots and a bounded FIFO response store for request variables (D-043).
- Request-variable paths for response status, request/response headers, whole bodies and JSONPath extraction such as `{{login.response.body.$.token}}` (D-044).
- XPath 1.0 extraction for XML bodies such as `{{items.response.body.//item/@id}}`, with parse-time validation and comma-joined node sets (D-045).
- Unified `Resolver` precedence (prompt → request variable → file variable → environment → `$shared` → system) with `UnresolvedPolicy` for `block`/`warn` and sensitivity preserved across every layer (D-046).
- Added a `variable_interpolation` fuzz target and four resolver property tests (256 cases each) for panic-free interpolation, cycle termination and masking; `deny.toml` now allows `BSD-3-Clause` for `encoding_rs` (D-047).

### Added (M4 - HTTP executor + CLI)
- Pure HTTP model types: `PreparedRequest`, `SendOptions`, `ProxyConfig`, `Timing`, `RawResponse` and a typed `SendError` with stable `SendErrorKind` (M4-T2).
- In-memory `CookieJar` with correct domain/path/expiry matching, JSON persistence and redacted `Debug` output; sensitive headers are masked in all debug output (M4-T2).
- Object-safe async `Transport` seam with cooperative cancellation, a scripted `MockTransport` and shared body-size truncation (M4-T3).
- Native `ReqwestTransport` on reqwest 0.13.5 with rustls/ring (no OpenSSL), gzip/brotli/deflate, streamed body caps, proxy/exclusion and timeout policy, TLS verification by default, redirect following and cookie replay; 11 wiremock integration tests (M4-T4).
- Request preparation from parsed requests: resolved URLs/headers/bodies, Basic and Bearer auth, form/multipart bodies, canonicalized file includes with workspace-escape and symlink rejection, and typed unresolved-variable diagnostics (M4-T5, D-050).
- Response formatting with `pretty`/`raw`/`json` modes, redacted headers, binary/image summaries and `.httpresp` serialization; snapshot-covered by 4 `insta` fixtures (M4-T6, D-051).
- Deterministic copy-as-cURL generation with redacted headers, URL credentials/query fields and JSON/form fields; 4 snapshot fixtures (M4-T7, D-052).
- CLI with `send`, `curl`, `check` and `envs`; environment loading from Zed settings/JSON/`.env`, documented exit codes (0/1/2/3/4), `--output`, `--no-color` and `--fail-on-http-error` (M4-T8, D-053).
- Six end-to-end CLI tests against a local server covering all selection flags, formats, output files, tasks.json-style argv and exit codes (M4-T9).

### Verified in M4
- Clean clone at `60d946f` passed check, fmt, clippy `-D warnings`, full workspace tests (0 failed), doc-tests, docs, root + fuzz `deny check` and `cargo audit` (281 locked crates, no vulnerabilities).
- 11 wiremock transport tests and 6 CLI end-to-end tests cover local HTTP execution, redirects, cookies, cancellation, body caps, all selection flags, formats, output files, tasks.json-style argv and exit codes 3/4.
- Sensitive headers, URL credentials/query fields and JSON/form fields are asserted redacted in formatter snapshots, cURL snapshots and CLI e2e tests.
- Nightly fuzz smoke, WASM build, Zed UI, GitHub Actions and real proxy/TLS endpoints remain CI-only in this environment.

### Added (M5 - LSP base)
- Native `restclient-lsp` binary on pinned `tower-lsp-server 0.23.0` / `ls-types 0.0.6`, advertising only incremental text sync, document symbols and folding until later milestones implement more features (D-054).
- Versioned `DocumentStore` with in-order full/incremental edits, clamped malformed ranges and UTF-16-safe document snapshots shared with the parser (D-026).
- Debounced (150 ms) syntax and variable diagnostics with stale-version suppression, `didClose` clearing and fixed value-free messages (D-055).
- Document symbols for requests (`# @name` or `METHOD /path`) and one folding range per `###` block, with all ranges converted through `LineIndex`.
- Stderr-only `RESTCLIENT_LOG` tracing; stdout remains protocol-only, verified against the real binary in a subprocess transcript.
- In-process LSP transcripts for initialize/shutdown, diagnostics publish/clear, the full sync→diagnostics→symbols→folding→shutdown flow and malformed input handling (D-056).

### Known limitation (M5)
- Diagnostics still use an empty environment set even though M6-T3 added loaders for execution: variables defined only in settings/environment files are reported as unresolved there. System expressions and saved-request response variables are skipped rather than falsely reported.

### Verified in M5
- Full workspace check, fmt, clippy `-D warnings`, tests, root + fuzz `deny check` and `cargo audit` (300 locked crates, no vulnerabilities).
- 24 LSP unit tests plus 6 transcript tests cover protocol framing, sync, diagnostics, symbols, folding, malformed input and stderr-only logging.
- Nightly fuzz smoke, WASM build, Zed UI, GitHub Actions and real proxy/TLS endpoints remain CI-only in this environment.

### Added (M6 - LSP execution, complete)
- Typed `restclient` settings with secret-safe `Debug`, defaults for every §5.4 key, workspace-root capture and capability-gated background `workspace/configuration` fetch (M6-T1, D-057).
- Off-loop `ExecutionService` over the `Transport` seam with per-id cancellation, a bounded response cache and value-free typed errors (M6-T2, D-058).
- Native `ReqwestTransport` wired into `Backend`, settings-to-`SendOptions` mapping, workspace environment/dotenv loading behind a native system provider, and off-loop `didChangeConfiguration` refresh (M6-T3, D-059).
- Code lens and command capabilities: four value-free lenses per request for Send/Copy as cURL/Cancel/Open Last Response, with UTF-16 ranges and stable argument shapes (M6-T4, D-060).
- `workspace/executeCommand` dispatch for all five commands: off-loop sends, cancellation, redacted copy-as-cURL via `to_curl`, cached-response summaries and fixed JSON-RPC errors (M6-T5, D-061).
- Response presentation via `ResponsePresenter`/`DocumentPresenter`: redacted `.httpresp` files under `responseDir`, sanitized labels, last-N rotation and `window/showDocument` reveal; `presentation: auto` now resolves to `document` and `maxResponses` defaults to 5 (M6-T6, D-062).
- Capability-gated `window/workDoneProgress` around each send and a final value-free `window/showMessage` with status, time, size and response path; `presentation: message` writes the response but skips opening it, while `terminal` stays the tasks.json fallback (M6-T7, D-063).
- `restclient.cancel {id}` now ends progress as `cancelled` and shows a fixed cancellation message; a slow-transport transcript proves the message loop stays responsive during an in-flight send (M6-T8, D-064).
- A single golden transcript covers initialize → didOpen → codeLens → send → progress → showDocument/showMessage → cancel → shutdown and audits redaction of notifications and a real `.httpresp` file (M6-T9, D-065).

### Verified in M6
- Clean clone at `be24600` with `CARGO_TARGET_DIR` under the repo passed check, fmt `--check`, clippy `-D warnings`, workspace tests (291 passed, 0 failed; 41 LSP unit + 43 LSP integration/protocol), docs, doc-tests, root + fuzz `deny check`, and `cargo audit` (300 locked crates, no vulnerabilities). Tagged locally `m6-done`.
- LSP coverage includes 41 unit tests and 43 integration/protocol tests (including response-presentation, progress/message, cancellation and full end-to-end transcripts); no network is used in LSP tests.
- Nightly fuzz smoke, WASM build, Zed UI, GitHub Actions and real proxy/TLS endpoints remain CI-only in this environment.

### Added (M7 - WASM binary management)
- Automatic `restclient-lsp` resolution: `binary.path` → `PATH` → verified cache → latest stable GitHub release, with Zed installation-status transitions (D-067/D-068).
- SHA-256 verification against the exact `SHA256SUMS` archive line **before** extraction; only verified binaries are cached and marked, stale versions are removed and failures use fixed value-free messages (D-069).
- Zed settings are forwarded from both extension hooks under the `restclient` configuration section; values are never logged or embedded in command arguments (D-070).
- `.github/workflows/release.yml` builds eight targets (macOS, glibc/musl Linux, Windows), packages exact asset names and uploads one `SHA256SUMS`; `scripts/package_release.py` provides stdlib-only naming/packaging/checksums with local tests (D-071).
- README, SETTINGS and ARCHITECTURE now document automatic install, overrides, first-run network access and unsupported-platform/offline limitations.

### Verified in M7
- Workspace check, fmt `--check`, clippy `-D warnings` and tests (318 passed, 0 failed; 41 LSP unit + 43 LSP integration/protocol + 27 extension tests) at M7-T6.
- `release.yml` parses as YAML; 4 Python packaging tests cover all eight asset names, tar/zip layout and GNU `SHA256SUMS` format; a Rust test asserts the workflow mirrors the extension's asset contract.
- Dependency checks (root + fuzz `deny check`, `cargo audit`) were last green at M7-T1 with 306 locked crates; no new dependencies were added afterwards.
- WASM build (`wasm32-wasip2` target missing locally), Zed dev-extension UI, GitHub Actions execution, cross compilation, nightly fuzz smoke and a real release download remain CI-only in this environment. The OQ-006 repository placeholder blocks automatic install until the real repository is supplied.

### M7-GATE
- Clean clone at `c4d46b5` passed check, fmt `--check`, clippy `-D warnings`, all 318 workspace tests, docs, doc-tests, root + fuzz `deny check`, `cargo audit` (306 locked crates, 1571 advisories; a transient crates.io yanked-check timeout on the first attempt cleared on retry), release.yml YAML parse and 4 Python packaging tests.
- Tagged locally `m7-done` (not pushed). WASM build, Zed UI, GitHub Actions, cross compilation, nightly fuzz smoke and a real release download remain CI-only.

### Added (M8 - editor features)
- `completionProvider` advertises `{`, `$`, `.`, ` ` and `:` triggers; HTTP method, common header and per-header value completions use fixed tables, UTF-16 text edits and no I/O (M8-T1, D-072).
- Golden completion transcript plus unit tests cover classification, filtering and multibyte position conversion.
- `{{...}}` completion now offers file variables, active-environment/`$shared` names, system variables and `@name` request paths. Only names reach the provider, so no environment value appears in labels, docs or edits (M8-T2, D-073).
- Added completion snapshots, a secret-leak golden transcript and a criterion benchmark (5k lines: ~180 µs p95, well under the 20 ms budget).
- `hoverProvider` now resolves variables with secrets masked, documents common headers and system variables, and previews named requests with redacted response bodies; unresolved tokens return no hover (M8-T3, D-074).
- Added hover snapshots and a golden transcript that sends through a scripted transport and asserts neither environment, response-body nor cookie secrets appear in hover payloads.
- `definitionProvider`, `referencesProvider` and `renameProvider` (`prepareProvider: true`) now navigate and rename file variables and `@name` requests with UTF-16 ranges, deterministic duplicate handling and value-free payloads (M8-T4, D-075).
- Added navigation unit tests and a golden transcript covering prepare failure, invalid rename and secret-free responses.
- `codeActionProvider` now exposes the send/copy-as-cURL/cancel/open-last-response commands, `Switch environment → <name>` actions and `Extract to file variable`, with dispatch-compatible arguments and deterministic UTF-16 edits (M8-T5, D-076).
- Added code-action unit tests and a golden transcript asserting that no environment or file-variable secret reaches a title, argument or response. "Convert cURL to request" remains deferred to M9 cURL import.
- `workspace/executeCommand` now handles `restclient.switchEnvironment`, `restclient.clearCookies` and `restclient.clearHistory`, with all eight command IDs advertised (M8-T6, D-077).
- Environment switching updates settings and derived variables without restart; stale arguments and unknown environments return fixed errors. Added dispatch, settings, cookie-jar and golden transcript coverage with no secret values in results.
- One combined golden transcript now walks completion → hover → definition/references/prepareRename/rename → codeActions → executeCommand and checks every response for leaked secret values (M8-T7, D-078).
- The 5k-line completion benchmark was re-run at 198.12 µs mean / 173.58 µs p95, under the 20 ms budget and with no >20% regression from the M8-T2 baseline.
- README, SETTINGS, QA, ARCHITECTURE and this changelog document the M8 editor features and commands, plus the Zed-LSP visibility, `# @env` and history-clearing limitations.

### Known limitation (M8)
- `# @env <name>` is recognised by the parser but is not applied by the LSP; switch environments through settings, a code action or `restclient.switchEnvironment`. `restclient.clearHistory` clears cached records but leaves already-written `.httpresp` files and in-flight requests alone.

### M8-GATE
- Clean clone at `540d930` passed check, fmt `--check`, clippy `-D warnings`, 362 workspace tests, docs and doc-tests (0 failed), including the combined M8 corpus.
- Root + fuzz `cargo deny check` returned `advisories ok, bans ok, licenses ok, sources ok`; `cargo audit` scanned 306 crates against 1571 advisories with exit 0. Four packaging tests and release.yml YAML parse pass.
- Tagged locally `m8-done` (not pushed). WASM build, Zed UI, GitHub Actions, cross compilation, nightly fuzz smoke and real download remain CI-only.

### Added (M9 - P1 features)
- Prompt variables can now be supplied non-interactively: CLI `send` accepts repeatable `--prompt NAME=VALUE` and `--public-prompt NAME=VALUE` plus piped `NAME=VALUE` stdin, while the LSP reads `prompts`, `publicPrompts` and `RESTCLIENT_PROMPT_<NAME>` (M9-T0, D-080). Prompt values are secret by default, and `ResolvedValue`, CLI and LSP debug output mask them.
- GraphQL requests with `X-Request-Type: GraphQL` now validate the documented JSON `query`/`variables` envelope, add `Content-Type: application/json` when absent, and return fixed typed errors for malformed bodies (M9-T1, D-081).
- Added a pure cURL importer and the `Convert cURL to request` code action. It handles methods, headers, cookies, raw/form bodies, basic credentials, quoting and line continuations, and replaces the selection with UTF-16-safe edits under a fixed title (M9-T2, D-082).
- Added bounded persistent request history when `historyEnabled` is set. Default entries store redacted metadata, no bodies and only scheme/host targets; `allowUnredactedHistory` is an explicit default-off opt-in for raw bodies, URLs and headers. Files are atomic, capped by `maxResponses`, use `0600`/`0700` permissions on Unix, and are removed by `restclient.clearHistory` (M9-T3, D-083).
- Added HTTP Digest authentication for `Authorization: Digest user:pass` / `Digest user pass`. A single challenge/response retry supports RFC 2617/7616 MD5 and MD5-sess with `qop=auth` and `opaque`; credentials stay out of headers, logs and history (M9-T4, D-084).

### Verified in M3
- Clean clone of `078018c` passed check, fmt, clippy `-D warnings`, workspace tests (58 core), doc-tests, docs, root + fuzz `deny check` and `cargo audit`.
- Cycle detection, precedence, typed diagnostics and masking are covered by unit tests, four `proptest` invariants and two fuzz targets; `restclient-core` remains pure and unsafe-free.
- Nightly 60-second fuzz smoke, WASM build and Zed UI checks are delegated to CI and remain unverified locally.

### Verified in M1
- All eight query files compile and match their fixtures with `tree-sitter-cli 0.25.10` (counts in `docs/QA.md` §7; D-021/D-023/D-024).
- `extension.toml` and both language configs parse as TOML; the snippet file parses as JSON with seven entries.
- Zed dev-extension install and UI behaviour remain unverified locally; no Zed binary is available in this environment.

### Verified in M2
- `cargo check --workspace --all-targets`, `fmt --check`, clippy `-D warnings`, `test --workspace` (64 unit + 3 snapshot + 2 proptest + 1 boundary), doc-tests and `cargo doc --no-deps` are green.
- `cargo deny check` (root and fuzz workspace) and `cargo audit` (150 locked crates) pass.
- Fresh clean clone verification and parser benchmarks (434 µs / 4.38 ms) recorded in `docs/QA.md` §7.
- Nightly 60-second fuzz smoke and WASM build remain CI-only in this environment; no local nightly, cargo-fuzz, C++ toolchain or `wasm32-wasip2` target.

[Unreleased]: https://github.com/example/restclientzed/compare/v0.1.0...HEAD
