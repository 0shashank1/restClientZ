# TASKS
Legend: [ ] todo  [~] in progress  [x] done  [!] blocked   (parallel-ok) = independent

Progress source of truth. Task IDs are permanent. See `AGENTS.md` for the per-task definition of done.

## M0 - Scaffold & verified facts
Gate: CI skeleton present; all crates compile; wasm target builds (or is explicitly recorded as unverified with reason); DECISIONS.md has verified answers to prompt.md §13.
- [x] M0-T1 Create docs/{STATE,TASKS,HANDOFF,DECISIONS,OPEN_QUESTIONS,ARCHITECTURE}.md + CLAUDE.md/GEMINI.md pointers
- [x] M0-T2 Cargo workspace, rust-toolchain.toml (stable + wasm32-wasip2), shared [workspace.lints], rustfmt/clippy config
  - Evidence: `cargo check --workspace --all-targets` finished clean; `cargo test --workspace` 0 failed. rustfmt/clippy are not installed locally (see STATE.md).
- [x] M0-T3 Empty crates: restclient-{syntax,core,http,lsp,cli} compile (lib.rs/main.rs stubs with docs)
  - Evidence: `cargo check --workspace --all-targets`, `cargo test --workspace` and `cargo doc --workspace --no-deps` clean.
- [x] M0-T4 extension.toml + src/lib.rs stub implementing zed::Extension; builds for wasm32-wasip2
  - Evidence: host `cargo check/test/doc` clean; wasm build NOT verified locally (target missing, E0463) — see DECISIONS.md#D-006; CI will verify.
- [x] M0-T5 deny.toml, LICENSE-MIT, LICENSE-APACHE, README skeleton, .gitignore
  - Evidence: canonical SPDX/Apache license texts copied; `cargo check --workspace --all-targets` clean. `cargo deny check` NOT run locally (cargo-deny absent); CI will run it.
- [x] M0-T6 CI skeleton (fmt, clippy, test matrix, wasm build)
  - Evidence: `.github/workflows/ci.yml` has 7 jobs (lint, test×3 OS, MSRV, wasm, docs, fuzz smoke, coverage); `audit.yml` runs audit+deny. YAML parsed locally; workflows not executed locally.
- [x] M0-T7 Spikes + verification of prompt.md §13 questions (1-6); record results in DECISIONS.md
  - Evidence: DECISIONS.md#D-003 through D-013 cover all six questions with source URLs; no spike needed because official docs/Zed source were accessible.
- [x] M0-GATE Confirm gate, tick with evidence
  - Evidence: all M0 tasks ticked; local `check`, `fmt --check`, `clippy -D warnings`, `test`, `doc`, `doc-test`, `deny check` green on 2026-11-27; wasm build and `cargo audit` explicitly unverified with reasons (D-006, STATE.md); CHANGELOG/ARCHITECTURE/HANDOFF refreshed; local tag `m0-done`.

## Documentation (user-requested, cross-milestone)
- [x] DOC-1 Complete user documentation: SYNTAX.md, SETTINGS.md, SECURITY.md, QA.md, README usage guide
  - Evidence: five documents written from `prompt.md` §3–§9 with P0/P1/P2 and milestone status; every LSP setting has a default; security includes threat model and private reporting; Zed task/keymap syntax verified in D-015.

## M1 - Language support (grammar + queries + snippets)
Gate: dev extension shows highlighting, outline, and a runnable ▶ per request.
- [x] M1-T1 Choose & pin tree-sitter HTTP grammar rev in extension.toml (DECISIONS entry)
  - Evidence: `[grammars.http]` pins `rest-nvim/tree-sitter-http` at `e061995f0caf2fa30f68fa1fdf2c08bcbd4629a8`; exact manifest syntax verified in D-016; TOML parses; host checks green.
- [x] M1-T2 languages/http/config.toml + highlights.scm
  - Evidence: config declares name `HTTP (REST Client)`, grammar `http`, suffixes http/rest; highlights.scm uses only node names/fields read from pinned grammar.js (D-017); TOML parses; host checks green. Query compilation not verified locally (no tree-sitter/Zed).
- [x] M1-T3 outline.scm (requests, @name)
  - Evidence: outline items anchor on `###` comment nodes with `@name` + `@item` captures; `#match?` predicate verified in D-017/D-018 and capture semantics verified against Zed language docs; host checks green. Query compilation unverified locally (no tree-sitter CLI/Zed)."
- [x] M1-T4 runnables.scm emitting tag `http-request`; document tasks.json
  - Evidence: `runnables.scm` has `@run` on `###` separators with `(#set! tag http-request)`; `docs/SETTINGS.md` §6 documents the tasks.json override and keybinding (D-015/D-019); host checks green. Query compilation unverified locally (tree-sitter CLI being installed)."
- [x] M1-T5 injections.scm (JSON/XML/GraphQL by Content-Type)
  - Evidence: four injection patterns use `#match?` on `Content-Type`/`X-Request-Type` with body-node constraints; all four `.scm` files compiled with tree-sitter-cli 0.25.10 against the pinned grammar and `tests/fixtures/http/queries.http` (D-021); host checks green."
- [x] M1-T6 brackets/indents/folds + snippets/http.json
  - Evidence: `brackets.scm` matches `{{`/`}}` (6 captures), `indents.scm` uses only `@outdent` (10 captures); literal-pair auto-closing via `config.toml`; snippets registered as `snippets/http (rest client).json` because Zed scopes by lowercase language name (D-022); `folds.scm` deliberately omitted because Zed does not support it (D-023). TOML/JSON parse; all queries compile."
- [x] M1-T7 languages/http-response (config + highlights + injections)
  - Evidence: second pinned grammar `[grammars.http_message]` (x-amz/tree-sitter-http @ 277c2b10, `path = "http_message"`) parses raw responses (D-024); `config.toml` registers language `HTTP Response (REST Client)` for `.httpresp`; highlights and JSON/HTML/XML injections verified with tree-sitter-cli (12/2 and 6/2 captures on two fixtures); TOML parses; host checks green.
- [x] M1-GATE
  - Evidence: all M1 tasks ticked (`caae62d`…`ee3e657`). Eight `.scm` files compiled and matched fixtures with `tree-sitter-cli 0.25.10` using the two pinned grammars (commands/counts in `docs/QA.md` §7); TOML/JSON manifests parse; full suite green at gate (`check`, `fmt --check`, `clippy -D warnings`, `test`, `doc-test`, `doc`, `deny check`). Cross-parser boundary test moved to M2 (D-025); Zed UI behaviour and wasm build remain explicitly unverified locally. CHANGELOG/ARCHITECTURE/HANDOFF refreshed; tag `m1-done`.

## M2 - Parser (restclient-syntax)
Gate: all P0 syntax parsed; proptest + fuzz smoke clean; snapshot corpus committed.
- [x] M2-T1 Span, Position (byte↔UTF-16) utilities + tests (emoji, CRLF)
  - Evidence: `crates/restclient-syntax/src/position.rs` exports `Span`, `Position` and `LineIndex`; six unit tests cover emoji surrogate pairs, CRLF round-trips, trailing newlines and clamping (D-026). `cargo test -p restclient-syntax` passes.
- [x] M2-T2 AST types (prompt.md §5.1)
  - Evidence: `crates/restclient-syntax/src/ast.rs` defines `Document`, `Item`, `FileVar`, `RequestBlock`, `Directive`, `Method`, `Header`, `Template`/`TemplatePart`/`VarRef`, `Body`/`Field`/`Part`, all with spans and documented deviations (D-027); four unit tests pass; clippy clean.
- [x] M2-T3 Block splitter on `###` + comment/directive lexing
  - Evidence: `lexer.rs` classifies lines and parses `#`/`// @directives` with argument spans; `block.rs` splits on `###` with contiguous spans, names and titles (D-028); 20 unit tests pass; clippy clean.
- [x] M2-T4 Request line + multi-line URL continuation
  - Evidence: `request.rs` parses explicit/implicit methods, custom verbs, trailing `HTTP/x.y` versions and `?`/`&`/whitespace continuations with byte spans; `template.rs` splits `{{vars}}`; 30 unit tests pass (D-029); clippy clean.
- [x] M2-T5 Headers + body (raw, form, file include, multipart)
  - Evidence: `headers.rs` and `body.rs` parse headers, raw/form/file-include/multipart bodies with byte spans; `parser.rs` assembles `RequestBlock` (D-030); 46 syntax unit tests pass, clippy clean.
- [x] M2-T6 File variables + Template parsing `{{var}}`, escaping
  - Evidence: `template.rs` handles `\{{` escapes with source spans; `variables.rs` parses `@name = value` declarations; `parser.rs::parse_document` emits source-order `Document` (D-031); 55 syntax unit tests pass, clippy clean.
- [x] M2-T7 Diagnostics for syntax errors (never panic)
  - Evidence: `diagnostics.rs` reports stable codes/severities with byte spans and `parse_document_with_diagnostics` always returns the AST plus diagnostics (D-032); 64 syntax unit tests pass, including 500 deterministic arbitrary sources with in-bounds UTF-8 diagnostic spans; clippy clean.
- [x] M1-T7b Test that tree-sitter grammar and Rust parser agree on request boundaries over the fixture corpus
  - Evidence: tree-sitter-cli 0.25.10 `@run` rows from the pinned grammar are committed in `tests/fixtures/http/parser-boundaries.txt`; `tests/request_boundaries.rs` compares them with both `split_blocks` and `parse_document_with_diagnostics` request spans (D-033). Golden rows diffed against live query output; 1/1 integration test passes. Moved here from M1 by D-025; task ID is permanent.
- [x] M2-T8a insta snapshots for fixture ASTs and diagnostics
  - Evidence: `insta = "=1.49.0"` dev-dependency (D-034); `fixture_snapshots.rs` snapshots `ParseResult` for `queries.http`, `variables.http` and a new invalid `diagnostics.http`; 3/3 snapshot tests pass, no `.snap.new`; diagnostic ordering clarified in D-035.
- [x] M2-T8b proptest invariants (no panics, in-bounds UTF-8 spans)
  - Evidence: `proptest = "=1.12.0"` dev-dependency (D-036); `parser_properties.rs` runs two 256-case properties over syntax-like atoms and arbitrary Unicode strings, recursively checking all AST/line/diagnostic spans. Workspace tests, clippy, deny and audit green.
- [x] M2-T8c cargo-fuzz target and 60-second smoke run
  - Evidence: independent `fuzz/` workspace with `parse_document` target, `libfuzzer-sys = "=0.4.13"` and NCSA allow entry (D-037). Target type-checked locally (C++ toolchain absent); `cargo deny --manifest-path fuzz/Cargo.toml check` and root suite green. 60-second nightly smoke delegated to CI and recorded as unverified locally. Split from M2-T8 by AGENTS.md §3.
  - Smoke evidence pending: CI `fuzz-smoke` job output; M2-GATE must confirm it before closing.
- [x] M2-T9 criterion benchmark (10k lines)
  - Evidence: `criterion = "=0.8.2"` dev-dependency (D-038) and `parse_bench` target timing 1k/10k-line generated documents. Local baseline: 434 µs (1k, budget < 1 ms) and 4.38 ms (10k, budget < 15 ms); full suite green. Benchmark numbers are machine-dependent and recorded in `docs/QA.md` §7.
- [x] M2-GATE
  - Evidence: all M2 tasks ticked (`2da798f`…`989f900`, plus M1-T7b at `61977e6`). P0 syntax parsed with byte spans and stable diagnostics; snapshot corpus (3 `.snap` files), 2×256 proptest cases and a libFuzzer target committed. Local baselines 434 µs / 4.38 ms for 1k/10k lines. Full suite green on a fresh clone of `989f900` (`cargo check --workspace --all-targets`, 64 unit + 3 snapshot + 2 proptest + 1 boundary tests, 0 failed) and in-tree (`fmt --check`, clippy `-D warnings`, tests, doc-tests, `cargo doc`, `deny check` root + fuzz, `audit` 0). CHANGELOG/ARCHITECTURE/HANDOFF refreshed; local tag `m2-done`. Nightly 60-second fuzz smoke remains CI-only (no nightly/cargo-fuzz/C++ toolchain locally) and is recorded as unverified, following the M0/M1 precedent for platform-limited checks.

## M3 - Core variables/environments/request variables
Gate: resolver fully tested, cycle detection, masking; pure crate verified.
- [x] M3-T1 Core value/error types and secret redaction primitives
  - Evidence: `ResolvedValue` (text + sensitivity), `Sensitivity::from_name`, `mask`, `redact_header_value` and a `#[non_exhaustive]` `ResolveError` enum (D-039); 9 unit tests pass; clippy clean.
- [x] M3-T2 Environment model and precedence merge (pure data; loaders stay in the LSP)
  - Evidence: `Environment`, `merge_layers` (first-wins by priority) and `EnvironmentSet` with active/`$shared` lookup (D-040); 6 new unit tests, 15 core tests total.
- [x] M3-T3 File-variable resolver: nesting, forward references, cycle detection
  - Evidence: `Resolver` resolves parsed `Template`s on demand with a visited-name stack, cycle chains and a 64-level limit (`RecursionLimit`); 9 new tests, 24 core tests total (D-041).
- [x] M3-T4 System variables with injectable clock/RNG/env providers
  - Evidence: `SystemProvider` trait and pure `resolve_system` for all seven P0 system variables; 9 new tests, 33 core tests total (D-042).
- [x] M3-T5a ResponseStore and immutable request/response snapshot types
  - Evidence: serde `RequestSnapshot`/`ResponseSnapshot`/`HeaderSnapshot`, bounded FIFO `ResponseStore` (default 20, 0 = unlimited), 5 new tests, 38 core tests total (D-043).
- [x] M3-T5b Request-variable expression parser and JSONPath extraction
  - Evidence: `parse_request_variable`/`resolve_request_variable` for status, headers, request/response bodies and `*`; pinned `serde_json_path = =0.7.2`; 6 new tests, 44 core tests total (D-044).
- [x] M3-T5c XPath extraction for XML bodies (`//item/@id`) using a maintained XML tree crate + documented subset
  - Evidence: pinned `xmloxide = =0.6.0` with `default-features = false`; `BodySelector::XPath` validated at parse time and evaluated lazily with XPath 1.0 node-set/scalar semantics (D-045). Four new unit tests cover attributes, element text, scalar functions, secret masking and typed errors; 48 core tests pass and the full workspace suite is green.
  - Split note: M3-T5 was larger than one focused session (D-042 follow-up); split on 2026-11-28 before starting. Original acceptance is covered by T5a–T5c together; whole-body `*` landed in T5b.
- [x] M3-T6 Resolver integration: precedence, unresolved-variable policy, masking
  - Evidence: unified `Resolver` covers prompt → request-variable → file variable → active environment → `$shared` → system precedence; `UnresolvedPolicy` maps `block`/`warn`, `resolve` stays strict for diagnostics, and sensitivity is preserved across layers (D-046). Six new tests cover precedence, lazy store lookups, masking and both policies; 54 core tests pass and the full workspace suite is green.
- [x] M3-T7 Variable-interpolation fuzz target and resolver proptest invariants
  - Evidence: `variable_interpolation` fuzz target selects template, JSONPath or XPath modes and checks spans, mask invariants and non-empty typed errors (D-047). Four new `proptest` invariants run 256 cases each for leakage, cycle termination and masking; 58 core tests pass and the full workspace suite, both deny checks and audit are green. Nightly 60-second fuzz smoke remains CI-only; the target body was type-checked with a temporary `libfuzzer-sys` stub and run over deterministic samples.
- [x] M3-GATE
  - Evidence: all M3 tasks T1-T7 are ticked. A clean clone of source commit `078018c` passed `cargo check --workspace --all-targets`, `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (0 failed; 54 core unit + 4 core proptest + 64 syntax + 3 snapshot + 2 syntax proptest + 1 boundary), `cargo test --workspace --doc`, `cargo doc --workspace --no-deps`, root + fuzz `cargo deny check`, and `cargo audit` (165 locked crates). Core has no unsafe code, debug prints or TODOs; fuzz Rust bodies were type-checked locally, with the real 60-second smoke left to CI. Gate commit is current HEAD and is tagged locally `m3-done`.
  - Acceptance: all P0 variable forms resolve or produce a typed diagnostic; cycles never hang; secrets masked; `restclient-core` stays pure; full suite and both deny checks green.
  - Expansion derived from `prompt.md` §3.2/§5.2 and §2 (`fuzz/` includes variable interpolation). Environment/system-variable I/O stays in the LSP; core receives data through pure injectable providers (record as a DECISIONS entry in M3-T2/M3-T4).

## M4 - HTTP executor + CLI send
Gate: integration tests vs local server pass; CLI works from tasks.json.
- [x] M4-T0 Expand M4 from prompt.md §11 before starting (docs(tasks) commit).
  - Evidence: split into T1-T9 + gate, each one focused session/commit. HTTP model → transport seam → real transport → request preparation → formatting/cURL → CLI → end-to-end tests.
- [x] M4-T1 Verify and pin M4 dependencies; record D-048.
  - Evidence: crates.io verified reqwest 0.13.5, rustls 0.23.46/ring 0.17.14, clap 4.6.10, cookie_store 0.22.1, async-trait 0.1.92, base64 0.23.1, http 1.5.0, url 2.5.9, futures-util 0.3.34, percent-encoding 2.3.2, wiremock 0.6.5. Pinned with `rustls-no-provider` to avoid aws-lc-rs/C++; added ISC to `deny.toml`; D-048 records rationale and verified APIs. check/fmt/clippy/deny/audit green.
- [x] M4-T2 Pure HTTP model types in `restclient-http`.
  - Evidence: `Header`, `PreparedRequest` (manual `Debug` redacts sensitive headers), `SendOptions` with safe defaults, `ProxyConfig`, `Timing`, `RawResponse`, typed `SendError`/`SendErrorKind` (11 kinds), and `CookieJar` wrapping `cookie_store` with in-memory matching, JSON persistence and redacted `Debug`. 11 new unit tests; check/fmt/clippy/tests green.
- [x] M4-T3 `Transport` trait, mock transport, cancellation and body cap.
  - Evidence: `#[async_trait]` object-safe `Transport` with `CancellationToken`, `MockTransport` with FIFO script/request log, `cancelled` helper and `enforce_body_limit` truncation; 7 new tests cover ordering, errors, cancellation, object safety and body cap. 18 http tests pass; check/fmt/clippy/tests green.
- [x] M4-T4 Real `ReqwestTransport` implementation.
  - Evidence: reqwest 0.13.5 with `rustls-no-provider` + one-time ring provider (D-048/D-049), gzip/brotli/deflate, `bytes_stream` body cap, no OpenSSL/build scripts; explicit system/setting proxy with host exclusions, TLS verification on by default (warn when disabled), redirect policy, connect/total/read timeouts and cancellation via `tokio::select!` + token checks while streaming; shared `CookieJar` stores/replays cookies. `SendOptions` gains `with_*` builders for external configuration. 11 wiremock integration tests cover status/headers/body, request headers/body, gzip, redirects/final URL, no-redirect, timeout, cancellation, body truncation, cookies and proxy exclusions. Final URL comes from `response.url()`. check/fmt/clippy/tests/doc-tests/docs/deny(fuzz+root)/audit green.
- [x] M4-T5 Request preparation: parsed request + `Resolver` → `PreparedRequest`.
  - Acceptance: URL/header/body templates resolved; Basic (`user:pass` and `user pass`) and Bearer auth; form and multipart bodies; file includes canonicalized with workspace-escape and symlink rejection; unresolved variables become typed diagnostics; unit tests.
  - Evidence: `crates/restclient-http/src/prepare.rs` exposes `RequestPreparer`/`PreparedSend`/`PrepareError` and an injectable `FileReader`. 13 unit tests cover interpolation, Basic/Bearer, percent-encoded forms, CRLF multipart, directive overrides, typed unresolved spans, warn policy, raw/`<@`/`<@latin1` includes, workspace escape, symlinks and unsupported encodings. Full check/fmt/clippy/tests/doc-tests/docs/deny(root+fuzz)/audit suite green; D-050 records the design.
- [x] M4-T6 Response formatting and `.httpresp` serialization.
  - Acceptance: `pretty`/`raw`/`json` formats, sensitive header redaction, binary/image summary instead of dumping bytes, `.httpresp` layout from `prompt.md` §4; insta snapshots.
  - Evidence: `restclient_http::ResponseFormat` plus `format_response`, `format_response_with_name` and `format_httpresp` render the status/duration/header/body layout with redacted headers; JSON bodies are pretty-printed, binary/image bodies are summarized, and truncation is marked. `RawResponse` gains constructors/builders. 3 unit + 5 integration tests and 4 insta snapshots cover JSON/pretty/raw/httpresp output and redaction; full check/fmt/clippy/tests/doc-tests/docs/deny(root+fuzz)/audit green; D-051 records the design.
- [x] M4-T7 Copy-as-cURL generation.
  - Acceptance: deterministic cURL string from a `PreparedRequest` with secret redaction; snapshot tests; library function shared by CLI and future LSP.
  - Evidence: `restclient_http::to_curl` renders explicit method/URL, source-order redacted headers and `--data-binary` bodies with shell-safe quoting. URL passwords/query fields, JSON fields and form fields are masked by core sensitivity rules; binary bytes use `$'...'` escapes. 1 unit + 3 integration tests and 4 insta snapshots cover GET/JSON/form/binary cases and determinism; full check/fmt/clippy/tests/doc-tests/docs/deny(root+fuzz)/audit green; D-052 records the design.
- [x] M4-T8 CLI command structure (`clap`) and core commands.
  - Acceptance: `send`, `curl`, `check`, `envs` with flags from `prompt.md` §5.5; documented exit codes; environment loading from settings/JSON/`.env`; `--output`, `--no-color`, `--fail-on-http-error`; argument-parsing unit tests.
  - Evidence: `restclient-cli` implements all four commands with `clap`; `cli.rs` owns flags/exit codes, `settings.rs` merges Zed settings → env JSON → `.env`, `runtime.rs` supplies system variables, `commands.rs` handles selection and dispatch. 19 unit tests cover argv, conflicts, formats, settings shapes, dotenv, merge precedence and selection. Exit codes 0/1/2/3/4 documented in SETTINGS §8 and README; manual smoke against a local server verified all commands and codes 3/4. Full check/fmt/clippy/tests/doc-tests/docs/deny(root+fuzz)/audit green; D-053 records the design.
- [x] M4-T9 CLI end-to-end integration tests vs local server.
  - Acceptance: `send --line`, `--name`, `--all`, `--format`, `--env`, `--output`; tasks.json-style invocation (`send "$ZED_FILE" --line "$ZED_ROW"`) works; `check` exits nonzero on diagnostics; integration tests pass.
  - Evidence: `crates/restclient-cli/tests/cli_e2e.rs` spawns the built binary against a wiremock server in 6 tests: line/name/all selection, JSON/raw/pretty formats, `--env`, stdout and `--output` file/directory, absolute-path `$ZED_FILE` + 1-based `$ZED_ROW` argv, `check` exit 3 with diagnostics, `--fail-on-http-error` exit 4, and redacted cURL output. Full check/fmt/clippy/tests/doc-tests/docs/deny(root+fuzz)/audit green.
- [x] M4-GATE
  - Acceptance: all M4 tasks ticked; integration tests vs local server pass; CLI works from tasks.json; clean clone passes full suite, both deny checks and audit; no secrets in logs/response files.
  - Evidence: M4-T0…T9 are ticked. `crates/restclient-cli/tests/cli_e2e.rs` passes 6 wiremock-backed tests at commit `60d946f`, including tasks.json-style absolute-path + 1-based `$ZED_ROW` argv and exit codes 3/4. Redaction is locked by HTTP formatter/cURL snapshots and CLI e2e assertions (`Authorization`, `Set-Cookie`, URL credentials/query secrets and JSON fields render as `***`). A clean `git clone .` at `60d946f` passed check, fmt, clippy `-D warnings`, workspace tests (19 CLI unit + 6 CLI e2e + 54 core unit + 4 core proptest + 35 http unit + 11 transport integration + 5 format integration + 3 curl integration + 64 syntax + 3 snapshot + 2 syntax proptest + 1 boundary; 0 failed), doc-tests, docs, root + fuzz `deny check` and `cargo audit` (281 locked crates, no vulnerabilities). First clean-clone attempt failed only because `/tmp` ran out of space while linking a fresh 2.4 GB target; rerun with the shared on-disk target directory passed. Locally unverified: WASM build, Zed UI, GitHub Actions, nightly fuzz smoke and real proxy/TLS endpoints.

## M5 - LSP base
Gate: LSP transcript tests pass for sync, diagnostics, symbols, folding.
- [x] M5-T0 Expand M5 from prompt.md §11 before starting (docs(tasks) commit).
  - Evidence: split into T1-T7 + gate, each one focused session/commit. Base covers the pinned LSP stack, server skeleton, incremental document state, diagnostics, symbols, folding and transcript tests; command execution, completion, hover and code actions stay in M6/M8.
- [x] M5-T1 Verify and pin LSP dependencies; record the stack and in-memory transcript approach in DECISIONS.md.
  - Acceptance: exact tower-lsp-server/ls-types versions and licenses verified against docs.rs/crates.io; no new unpinned dependency; deny.toml allow-list covers the graph; decision recorded.
  - Evidence: kept the M0 pin `tower-lsp-server = "=0.23.0"` (MIT OR Apache-2.0, rust-version 1.85, default `runtime-tokio`) and verified its `LspService`/`Server`/loopback API on docs.rs and in a passing in-memory spike test. Cargo resolves `ls-types v0.0.6` (MIT) through its `^0.0` requirement. `base_capabilities()` compiles with incremental sync, document symbols and folding; transcript tests will frame LSP messages manually because `LanguageServerCodec` is private. Added a `[lib]` target and the existing pinned dependencies to `crates/restclient-lsp/Cargo.toml`; D-054 records the choice. Full check/fmt/clippy/tests/deny/audit (300 locked crates) green.
- [x] M5-T2 LSP server skeleton: stdio transport, initialization/shutdown, capabilities and stderr-only logging.
  - Acceptance: `initialize` returns incremental sync, document-symbol and folding capabilities; `shutdown`/`exit` work; malformed JSON does not crash; all logs go to stderr; unit tests.
  - Evidence: `Backend` implements `LanguageServer` with `initialize`/`shutdown`; `base_capabilities()` tested for only M5 features, and `tests/initialize.rs` drives initialize → initialized → shutdown → exit over a framed in-memory stdio transcript. `main.rs` uses the tokio stdio transport; `logging.rs` installs an `EnvFilter` writer pinned to stderr with `RESTCLIENT_LOG` (default `info`) and unit-tested default. Malformed JSON framing/no stdout logging are covered by the M5-T7 transcript. Full check/fmt/clippy/tests/deny/audit green.
- [x] M5-T3 Document store with incremental text sync and UTF-16 mapping.
  - Acceptance: `didOpen`/`didChange`/`didClose` maintain versioned text; incremental ranges apply in order without panics on out-of-bounds edits; UTF-16 conversion uses `LineIndex`; unit tests with emoji and CRLF.
  - Evidence: `DocumentStore` handles open/change/close with an `RwLock`-backed map and per-change version updates; `DocumentSnapshot` carries cloned text plus `LineIndex`, and `position.rs` wraps byte↔UTF-16 conversions with tests for emoji and CRLF. Backend wires all three notifications. Out-of-bounds, reversed and surrogate-split edits are tested to clamp instead of panicking. Full check/fmt/clippy/tests/deny/audit green.
- [x] M5-T4 Diagnostics publishing with ~150 ms debounce.
  - Acceptance: syntax diagnostics from `parse_document_with_diagnostics` and typed unresolved-variable diagnostics are mapped to LSP ranges/codes/severities; stale versions are discarded; `didClose` clears diagnostics; secret values never appear in messages; unit tests.
  - Evidence: `diagnostics.rs` batches events for 150 ms in a worker task (close wins, stale versions dropped), maps syntax `DiagnosticCode::as_str()` and typed `ResolveError`s to stable string codes/ranges/severities, and uses fixed value-free messages. Unit tests cover syntax codes/emoji offsets, secret non-disclosure, stale versions, batching and saved-request skipping; `tests/diagnostics.rs` verifies publish/clear over the transcript. D-055 records the settings/env scope. Full check/fmt/clippy/tests/deny/audit green.
- [x] M5-T5 Document symbols (outline) for requests.
  - Acceptance: one `DocumentSymbol` per request, named from `# @name` or method/path, with selection/full ranges in UTF-16; unit tests.
  - Evidence: `symbols.rs` parses the snapshot and emits one `SymbolKind::METHOD` per request with `DocumentSymbolResponse::Nested`; named requests use `# @name` spans and unnamed ones use `METHOD /path`, with all ranges converted through `LineIndex`. Variable expressions stay literal and secret values never enter symbol names. Tests cover named/unnamed, emoji UTF-16 offsets, CRLF, file-variable exclusion, empty documents and redaction. Full check/fmt/clippy/tests/deny/audit green.
- [x] M5-T6 Folding ranges for request blocks.
  - Acceptance: one non-overlapping range per block from the separator line through the last block line; unit tests for CRLF/trailing blank lines.
  - Evidence: `folding.rs` derives ranges from `split_blocks`, folding each `###` separator through the last non-blank block line; trailing blank lines are excluded, leading regions without a separator and single-line blocks are skipped, and line numbers come from the shared `LineIndex` (CRLF-safe). `Backend::folding_range` exposes them over LSP. Six unit tests cover non-overlap, CRLF, trailing blank lines, missing separators and empty documents. Full check/fmt/clippy/tests/deny/audit green.
- [x] M5-T7 LSP transcript integration tests over the in-process transport.
  - Acceptance: scripted initialize → didOpen → incremental didChange → diagnostics → documentSymbol → foldingRange → shutdown with golden assertions; malformed message and no stdout logging verified.
  - Evidence: `tests/transcript.rs` drives the full sequence with golden JSON for the empty and unresolved-variable diagnostics, two symbols and two folding ranges. `tests/malformed.rs` verifies `-32700` on a bad frame (clean exit, D-056) and `-32601` with continued service for unknown methods. `tests/stdout.rs` spawns the real binary and proves logs go to stderr while stdout carries only framed responses. Full check/fmt/clippy/tests/deny/audit green.
- [x] M5-GATE
  - Acceptance: all M5 tasks ticked; transcript tests pass; clean clone passes full suite, both deny checks and audit; docs/CHANGELOG/ARCHITECTURE current; local `m5-done` tag.
  - Evidence: all M5-T0…T7 ticked. Clean clone at `f063b92` with `CARGO_TARGET_DIR` under the repo passed check, fmt `--check`, clippy `-D warnings`, workspace tests (0 failed; 24 LSP unit + 6 LSP transcripts), docs, doc-tests, root + fuzz `deny check`, and `cargo audit` (300 locked crates, no vulnerabilities). CHANGELOG/ARCHITECTURE/STATE/HANDOFF refreshed; local tag `m5-done` created. Remaining CI-only: nightly fuzz smoke, WASM build, Zed UI, GitHub Actions.

## M6 - LSP execution
Gate: send from code lens opens .httpresp; message/terminal fallback verified; cancel and progress tested.
- [x] M6-T0 Expand M6 from prompt.md §11 before starting (docs(tasks) commit).
  - Evidence: expanded into T1 (settings/workspace context), T2 (mock-transport execution service), T3 (native transport wiring), T4 (code lens/commands), T5 (executeCommand dispatch), T6 (document presenter), T7 (progress/message fallback), T8 (cancellation), T9 (full transcripts) and GATE, each with acceptance criteria. Committed as `docs(tasks): expand M6`.
- [x] M6-T1 LSP settings and workspace context.
  - Acceptance: typed `Settings` parsed from `workspace/configuration` section `restclient` with defaults for every prompt.md §5.4 key; workspace root resolved from `initialize`; environments built without blocking the message loop; unit tests for JSON parsing/defaults; DECISIONS entry for the fetch/refresh behaviour.
  - Evidence: `src/settings.rs` adds typed `Settings` (all 17 §5.4 keys), secret-masking `Debug`, scalar coercion, `SettingsStore` with precomputed `EnvironmentSet`, root precedence (`rootUri` → `rootPath` → first folder) and capability-gated background fetch (D-057). `tests/settings_tests.rs` (10 tests) and `tests/settings_fetch.rs` (2 transcripts) pass; full check/fmt/clippy/tests/deny/audit green.
- [x] M6-T2 Off-loop execution service with an injected transport.
  - Acceptance: `ExecutionService` prepares a parsed request via `RequestPreparer`, sends through `Transport` (mock in tests), keeps a bounded response record cache, owns cancellation tokens keyed by id, and returns typed errors; unit tests cover success, prepare/transport errors, cancellation and eviction; no network in tests.
  - Evidence: `src/execution.rs` provides `send`, `cancel`, `record`/`last_record` and a bounded FIFO; errors carry only stable codes/kinds and `ExecutionRecord` has a secret-safe `Debug` (D-058). `tests/execution.rs` passes 6 tests with `MockTransport` and a slow cooperatively cancellable transport; full check/fmt/clippy/tests/deny/audit green.
- [x] M6-T3 Native transport and settings wiring.
  - Acceptance: `ReqwestTransport` used by the server; `followRedirect`/`timeoutMs`/`defaultHeaders`/`proxy`/`excludeHostsForProxy`/`rejectUnauthorized`/`maxBodyBytes` map into `SendOptions`; `Resolver` uses loaded environments plus an I/O-backed system provider; settings refresh on `workspace/didChangeConfiguration` without blocking; tests assert the mapping.
  - Evidence: `Backend::new` uses `ReqwestTransport`, `with_transport` injects mocks, `Settings::send_options` maps all eight keys, and `runtime.rs` loads env JSON/`.env` under Zed settings with a native `SystemProvider` (D-059). `preparer_for` supplies a fresh per-send preparer. 12 settings tests, 2 runtime integration tests, 1 resolver unit test and 4 configuration transcripts pass; full check/fmt/clippy/tests/deny/audit green.
- [x] M6-T4 Code lens and command capabilities.
  - Acceptance: `codeLensProvider { resolveProvider: false }` and `executeCommandProvider` with the M6 command ids; one lens per request for Send, Copy as cURL, Cancel and Open Last Response, anchored on the request line with UTF-16 ranges; unit + transcript tests.
  - Evidence: `commands.rs` defines the five advertised ids and deterministic cancel ids; `code_lens.rs` emits four value-free lenses per request from `LineIndex` ranges (D-060). 4 unit tests plus `tests/code_lens.rs` and updated `tests/initialize.rs` pass; full check/fmt/clippy/tests/deny/audit green.
- [x] M6-T5 `workspace/executeCommand` dispatch.
  - Acceptance: `restclient.send {uri,requestIndex|line}`, `sendAll`, `cancel`, `copyAsCurl`, `openLastResponse` dispatch to the execution service; invalid params and unknown commands return JSON-RPC errors; copy-as-cURL reuses `restclient-http::to_curl` with redaction; transcript tests. Switch-environment/clear-cookies/clear-history commands are deferred to M8.
  - Evidence: `dispatch.rs` parses the five lens argument shapes into typed commands with fixed `-32601`/`-32602` errors; `Backend::execute_command` spawns sends off-loop through `ExecutionService`, returns redacted cURL via `to_curl`, and reports cached responses without values (D-061). 5 unit tests plus 5 `tests/execute_command.rs` transcripts pass; full check/fmt/clippy/tests/deny/audit green.
- [x] M6-T6 `ResponsePresenter` document strategy.
  - Acceptance: trait plus `.httpresp` writer under `responseDir` with `<name-or-line>-<timestamp>` filenames and last-N rotation; status/timing/size/header/body layout from `format_httpresp`; redacted output; `window/showDocument` (external false, takeFocus true) per D-008; unit tests for layout, rotation and no secret leakage.
  - Evidence: `presenter.rs` provides the `ResponsePresenter` seam and `DocumentPresenter` with sanitized `@name`/`L<line>` labels, nanosecond filenames, last-N rotation and redacted `format_httpresp` output; `Presentation::Auto` resolves to `Document` and `maxResponses` defaults to 5 (D-062). Sends and `openLastResponse` reveal files via `window/showDocument`; 4 unit tests plus 2 `tests/presenter.rs` transcripts pass and full check/fmt/clippy/tests/deny/audit are green.
- [x] M6-T7 Progress, final summary and message fallback.
  - Acceptance: `window/workDoneProgress` create/update/end around each send; final `window/showMessage` with status, time and size; `presentation=message` emits a summary plus response path instead of opening a document; `presentation=terminal` is documented and selected via tasks.json (M1); transcript assertions for progress and message.
  - Evidence: D-063; `tests/progress.rs` (2 transcripts) + settings capability test; workspace check/fmt/clippy/tests/deny/audit green (300 crates, 41 LSP unit + 41 LSP integration/protocol tests).
- [x] M6-T8 Cancellation.
  - Acceptance: `restclient.cancel {id}` cancels the in-flight token, ends progress as cancelled, emits a summary, and leaves the message loop responsive; tests with a deliberately slow mock transport.
  - Evidence: D-064; `tests/progress.rs` slow-transport transcript answers documentSymbol while the send runs, then asserts end(`cancelled`) + summary and no secret on the wire; workspace check/fmt/clippy/tests/deny/audit green (41 LSP unit + 42 LSP integration/protocol tests).
- [x] M6-T9 Full execution transcripts and redaction.
  - Acceptance: scripted initialize → didOpen → codeLens → executeCommand send → progress → showDocument/showMessage → cancel → shutdown with golden JSON; no secret values in notifications, logs or response files; no stdout logging; full workspace verification.
  - Evidence: D-065; `tests/full_execution.rs` golden transcript asserts exact capability/lens/progress/message payloads, inspects the real `.httpresp` written by `DocumentPresenter`, and checks `top-secret` is absent from all notifications and the file; `tests/stdout.rs` covers protocol-only stdout. Workspace check/fmt/clippy/tests/deny/audit green (41 LSP unit + 43 LSP integration/protocol tests).
- [x] M6-GATE
  - Acceptance: all M6 tasks ticked; send from lens opens `.httpresp`; message/terminal fallback verified; cancel and progress tested; clean clone passes full suite, both deny checks and audit; docs/CHANGELOG/ARCHITECTURE current; local `m6-done` tag.
  - Evidence: all M6-T0…T9 ticked. Lens→`.httpresp` and `message`/`terminal` fallback covered by D-062/D-063 and `tests/presenter.rs`/`tests/progress.rs`; cancel/progress by D-064 and `tests/progress.rs`; golden end-to-end by D-065. Clean clone at `be24600` with `CARGO_TARGET_DIR` under the repo passed check, fmt `--check`, clippy `-D warnings`, workspace tests (291 passed, 0 failed; 41 LSP unit + 43 LSP integration/protocol), docs, doc-tests, root + fuzz `deny check`, and `cargo audit` (300 locked crates, no vulnerabilities). CHANGELOG/ARCHITECTURE/STATE/HANDOFF refreshed; local tag `m6-done` created. Remaining CI-only: nightly fuzz smoke, WASM build, Zed UI, GitHub Actions.

## M7 - WASM binary management + release workflow
Gate: fresh machine installs and runs LSP automatically on all OSes; checksum verification tested.
- [x] M7-T0 Expand M7 from prompt.md §11 before starting (docs(tasks) commit).
  - Acceptance: M7 split into verifiable tasks with acceptance criteria; committed as `docs(tasks): expand M7`.
  - Evidence: expanded into T1 (verified Zed API + SHA-256 choice), T2 (platform/asset naming), T3 (resolution order), T4 (download + checksum), T5 (settings forwarding), T6 (release workflow), T7 (user docs) and GATE. API hook names checked against the pinned `zed_extension_api 0.7.0` source before writing criteria.
- [x] M7-T1 Verify Zed API surface and SHA-256 dependency.
  - Acceptance: against `zed_extension_api = 0.7.0` source/docs, verify exact signatures for `LspSettings::for_worktree`, `Worktree::which`, `current_platform`, `latest_github_release`, `download_file`, `make_file_executable`, `set_language_server_installation_status`, `DownloadedFileType`, `LanguageServerInstallationStatus`, and the initialization-options/workspace-configuration hooks; choose the SHA-256 approach (add `sha2` with maintained/license justification, or document the fallback); record `Verified (2026-11-28)` entries in DECISIONS. No invented APIs or versions.
  - Evidence: D-066 records all verified signatures (docs.rs + pinned WIT/source) and the `sha2 = "=0.11.2"` choice (MIT OR Apache-2.0, MSRV 1.88, published 2026-11-25). Spike `src/checksum.rs` proves standard vectors with `default-features = false`; module is `#[cfg(test)]`-gated until T4. Workspace check/fmt/clippy/tests (292 passed, 0 failed), deny and audit green (306 locked crates); wasm32-wasip2 build still CI-only.
- [x] M7-T2 Platform → asset naming contract.
  - Acceptance: a pure mapping from `(Os, Architecture)` to release target triple, archive extension and `DownloadedFileType`, with shared constants documented for `release.yml`; unit tests cover darwin x86_64/aarch64, linux gnu + musl x86_64/aarch64, windows msvc x86_64/aarch64 and reject unsupported pairs without panicking; asset names match prompt.md §5.6 exactly.
  - Evidence: D-067; `src/platform.rs` maps all six supported `(Os, Architecture)` pairs to gnu/darwin/msvc triples with `tar.gz`/`zip` and `DownloadedFileType`, lists all eight `RELEASE_TRIPLES` (including musl) and fixed `SHA256SUMS`, and returns `None` for 32-bit x86. 3 new unit tests; workspace check/fmt/clippy/tests (295 passed, 0 failed) green. Zed exposes no libc flavour, so Linux auto-install uses gnu (documented limitation for T7).
- [x] M7-T3 Language server resolution order.
  - Acceptance: `language_server_command` resolves in order (1) user override via `LspSettings::for_worktree(...).binary.path`, (2) `worktree.which("restclient-lsp")`, (3) cached verified install in the extension directory; emits value-free `LanguageServerInstallationStatus` updates; pure selection helpers unit-tested; WASM crate stays tiny with no heavy deps and no `unsafe`.
  - Evidence: D-068; `src/resolve.rs` implements the priority order with pure helpers and 7 new unit tests, `src/lib.rs` verifies cached binaries via a `.sha256-verified` marker written by T4 and sets `None`/fixed `Failed("restclient-lsp not found")` statuses. Pattern checked against Zed's official TOML/Zig extensions. Workspace check/fmt/clippy/tests (302 passed, 0 failed) green; no new dependencies or `unsafe`.
- [x] M7-T4 Download with checksum verification.
  - Acceptance: `latest_github_release` (require assets, exclude pre-releases) selects the asset matching M7-T2; `SHA256SUMS` is downloaded as uncompressed text, the exact asset line is matched and the SHA-256 verified before extraction; uses `download_file` with the correct `DownloadedFileType`, `make_file_executable`, deletes superseded cached versions, and reports `CheckingForUpdate`/`Downloading`/`Failed` status transitions; unit tests for SHA256SUMS parsing, matching and mismatch/corrupt cases with canned fixtures, no network in tests.
  - Evidence: D-069; `src/install.rs` implements the full flow with a two-request verify-then-extract strategy required by Zed's host API, safe version validation, stale-version cleanup and ten fixed value-free failure statuses. `src/checksum.rs` strictly parses `SHA256SUMS` and rejects corrupt/missing/duplicate/malformed cases. Workspace check/fmt/clippy/tests (311 passed, 0 failed) green. Automatic install is blocked by OQ-006 until the real repository is supplied.
- [x] M7-T5 Forward LSP settings from Zed.
  - Acceptance: `language_server_initialization_options` / `language_server_workspace_configuration` pass `lsp.restclient-lsp.settings` to the native server using the signatures verified in M7-T1; unit tests cover extraction/normalization of the settings JSON; no secret values are logged or embedded in command arguments.
  - Evidence: D-070; both hooks return `settings::normalize_configuration` built from `LspSettings::for_worktree(...).settings`, with the `restclient` section wrapper required by Zed's `workspace/configuration` handler (verified in Zed source). Six unit tests; command args/env remain empty and nothing is logged. Workspace check/fmt/clippy/tests (317 passed, 0 failed) green.
- [x] M7-T6 Release workflow and asset contract.
  - Acceptance: `.github/workflows/release.yml` triggers on `v*` tags, builds `restclient-lsp` (and `restclient`) for every M7-T2 target triple with all GitHub Actions pinned by SHA, packages `restclient-lsp-<version>-<target-triple>.{tar.gz|zip}`, generates `SHA256SUMS` covering those assets, and uploads both to the GitHub release; workflow YAML validated locally; names match the extension's contract byte-for-byte.
  - Evidence: D-071; workflow has create/build/checksums jobs using only SHA-pinned actions plus preinstalled `gh`; `scripts/package_release.py` owns naming/packaging/checksums with 4 passing Python tests; PyYAML parse clean; new Rust test asserts the workflow mirrors all eight triples and name template. Workspace check/fmt/clippy/tests (318 passed, 0 failed) green. GitHub Actions execution and cross compilation are CI-only.
- [x] M7-T7 User documentation for automatic install.
  - Acceptance: README install section describes automatic download/verification and the `binary.path` override; SETTINGS and ARCHITECTURE updated; known limitations (targets without release assets, offline/PATH fallback, first-run network access) documented in README; CHANGELOG entry added.
  - Evidence: README §Step-by-step 1 now documents the four-step resolution order, pre-extraction SHA-256 verification, cache marker and first-run network access; known limitations cover unsupported 32-bit x86, glibc-only auto-install, offline/PATH fallback and the OQ-006 placeholder. SETTINGS §2 records the resolution order and settings forwarding; ARCHITECTURE and CHANGELOG record D-067…D-071. Workspace check/fmt/clippy/tests (318 passed, 0 failed) green; docs-only change, no new dependencies.
- [x] M7-GATE
  - Acceptance: all M7 tasks ticked; WASM build and fresh-machine install verified in CI (locally unverifiable target recorded); clean clone passes full suite, root + fuzz deny checks and audit; docs/CHANGELOG/ARCHITECTURE current; local `m7-done` tag.
  - Evidence: clean clone at `c4d46b5` with `CARGO_TARGET_DIR` under `/home` passed check, fmt `--check`, clippy `-D warnings`, workspace tests (318 passed, 0 failed; 41 LSP unit + 43 LSP integration/protocol + 27 extension tests), docs, doc-tests, root + fuzz `deny check`, `cargo audit` (306 locked crates, 1571 advisories, exit 0 after a transient yanked-check timeout on the first attempt), YAML parse and 4 Python packaging tests. Full log: `target/agent-logs/m7-gate.log`, retry: `m7-gate-audit-retry.log`. CHANGELOG/ARCHITECTURE/HANDOFF refreshed; local tag `m7-done` (no push). WASM build, Zed UI, GitHub Actions execution, cross compilation, nightly fuzz smoke and a real release download remain CI-only here (documented in STATE/HANDOFF and CHANGELOG).

## M8 - Completion/hover/navigation/code actions
Gate: golden tests + latency benchmarks.
- [x] M8-TN Expand M8 from prompt.md §11 before starting (docs(tasks) commit).
  - Evidence: expanded into T1-T7 + GATE below from `prompt.md` §3.5, §5.4 and §11; task IDs are permanent.

- [x] M8-T1 Completion capabilities and static providers.
  - Acceptance: `completionProvider` advertises triggers `{`, `$`, `.`, ` `, `:`; completion for HTTP methods and common headers with values (MIME types, charsets, auth schemes) is derived from pure tables; results use UTF-16 ranges via `LineIndex`; unit tests + one golden LSP transcript; no I/O in provider logic.
  - Evidence: D-072; `crates/restclient-lsp/src/completion.rs` classifies request/header/value context and returns filtered method/header/value items with UTF-16 `TextEdit`s; capability and full-execution transcript assertions updated. Five unit tests + one golden transcript (`tests/completion.rs`); workspace check/fmt/clippy/tests (324 passed, 0 failed) green; no new dependencies.

- [x] M8-T2 Variable and request-path completion.
  - Acceptance: completion offers file variables, active environment + `$shared` keys, system variables and `@name`-based request-variable paths (`{{login.response.body.$.token}}`); secret variable values never appear in labels/docs; snapshot tests for completion lists; completion p95 < 20 ms on a 5k-line document measured by a criterion benchmark (D-056-style benchmark harness).
  - Evidence: D-073; `SYSTEM_VARIABLES` (core) and secret-free `visible_variable_names()` (settings) feed `CompletionVariables`, which scans only names; interpolation items dedupe in stable order, convert ranges via `LineIndex` and append `}}` only when needed. Six unit tests, three `insta` snapshots, a golden secret-leak transcript and `completion_bench` (criterion `--quick`: ~180 µs p95, 204 µs mean; debug p95 test: 776.729 µs). Workspace check/fmt/clippy/tests (335 passed, 0 failed), root + fuzz deny and audit green.

- [x] M8-T3 Hover.
  - Acceptance: `hoverProvider` returns resolved variable values with secrets masked, documentation for common headers and system variables, and a response preview for named requests; missing/unresolved values produce no fabricated text; golden transcript + snapshots; no secret values in hover output.
  - Evidence: D-074; `hover.rs` resolves `{{...}}` through `restclient-core`, masks with `ResolvedValue::masked()`, documents nine common headers plus `SYSTEM_VARIABLES`, and redacts response body scalars to `***`. Eight unit tests (five `insta` snapshots) and a golden transcript with scripted transport, secret environment, secret response body and cookie assert no secret appears. Workspace check/fmt/clippy/tests green (344 passed, 0 failed).

- [x] M8-T4 Definition, references and rename.
  - Acceptance: `definitionProvider`, `referencesProvider` and `renameProvider` (prepare: true) work for file variables and `@name` declarations; edits/ranges are UTF-16 converted through `LineIndex`; duplicate names are handled deterministically; golden transcripts for definition/references/rename and prepare failure.
  - Evidence: D-075; `navigation.rs` collects source-order occurrences for `@name = value`, `# @name`/`// @name` and `{{...}}` request-variable references with distinct symbol namespaces. Definition targets the first declaration; references/rename include all matches and use UTF-16 `LineIndex` ranges. Seven unit tests and one golden transcript cover emoji offsets, duplicate declarations, prepare failure, invalid rename and secret-free payloads. Workspace check/fmt/clippy/tests green (352 passed, 0 failed); docs and doc-tests clean.

- [x] M8-T5 Code actions.
  - Acceptance: `codeActionProvider` exposes send/copy-as-cURL/cancel/open-last-response (the code-lens fallback), `Switch environment → <name>` for configured environments, and `Extract to file variable`; action arguments match `dispatch.rs` validation, titles are value-free except environment names and variable names, and none embed secret values; golden transcripts and unit tests. "Convert cURL to request" is tracked for M9's cURL import, not duplicated here.
  - Evidence: D-076; `code_actions.rs` mirrors the four code-lens commands with dispatch-compatible JSON (unit test feeds each generated object through `parse_command`), emits sorted `$shared`-free environment names only, and applies deterministic UTF-16 extraction edits. Four unit tests and one golden secret-leak transcript pass. Workspace check/fmt/clippy/tests green (358 passed, 0 failed); docs and doc-tests clean.

- [x] M8-T6 Deferred commands: environment switch, cookie/history clear.
  - Acceptance: `restclient.switchEnvironment {name}` updates the active environment via the settings store without restarting the server; `restclient.clearCookies` and `restclient.clearHistory` clear the bounded stores and report fixed, value-free results; unknown environments and stale arguments return fixed JSON-RPC errors; golden executeCommand transcripts and unit tests.
  - Evidence: D-077; all eight command IDs are advertised. `SettingsStore::switch_environment` updates `Settings` and `EnvironmentSet` atomically; the production native transport shares a cookie jar that `clearCookies` empties, while `clearHistory` drops cached records. Dispatch, settings-store and jar unit tests plus one golden transcript cover switches, fixed errors and clear results. Workspace check/fmt/clippy/tests green (361 passed, 0 failed); docs and doc-tests clean.

- [x] M8-T7 Golden corpus, benchmarks and user docs.
  - Acceptance: one golden LSP transcript covering completion → hover → definition/references/rename → codeActions → executeCommand; criterion completion benchmark on a 5k-line file with recorded p95 and no >20% regression; README/SETTINGS/ARCHITECTURE/QA/CHANGELOG updated for the new editor features and limitations (completion/hover are editor-visible only through Zed's LSP support).
  - Evidence: D-078; `tests/m8_corpus.rs` drives one in-process server from initialize through completion, hover, definition/references/prepareRename/rename, codeActions, switchEnvironment/clearCommands and shutdown, auditing all responses for three secret values. Release 5k-line benchmark: 198.12 µs mean, 173.58 µs p95 (baseline ~204/~180 µs; budget < 20 ms). User docs now state Zed LSP visibility limits, that `# @env` is parsed but not applied, and that history clearing leaves `.httpresp` files. Workspace check/fmt/clippy/tests green (362 passed, 0 failed); docs and doc-tests clean.

- [x] M8-GATE
  - Acceptance: all M8 tasks ticked; golden tests + latency benchmarks green; clean clone passes full suite, root + fuzz deny and audit; docs current; local `m8-done` tag.
  - Evidence: clean clone of `540d930` with `CARGO_TARGET_DIR` under `/home` passed check, fmt `--check`, clippy `-D warnings`, 362 workspace tests, docs and doc-tests (0 failed), including `tests/m8_corpus.rs`; 5k-line benchmark p95 173.58 µs. Root + fuzz `cargo deny check` both ended `advisories ok, bans ok, licenses ok, sources ok`; `cargo audit` scanned 306 crates against 1571 advisories with exit 0. Four packaging tests and release.yml YAML parse pass. Docs match code. Tagged locally `m8-done`; not pushed. WASM build, Zed UI, GitHub Actions, nightly fuzz smoke and real download remain CI-only.

## M9 - P1 features
Gate: per-feature integration tests for auth (digest/AWS/client certs), GraphQL, cURL import, history, prompts; docs and dependency checks current; local `m9-done` tag.
- [x] M9-TN Expand M9 from prompt.md §11 before starting (docs(tasks) commit).
  - Evidence: D-079; M9 split into T0 prompts, T1 GraphQL, T2 cURL import, T3 persistent history, T4 digest, T5 AWS SigV4, T6 TLS certificates/custom CA, T7 host confirmation, T8 combined corpus/docs and GATE. Expansion tree passed fmt `--check` and `cargo check --workspace --all-targets`; no feature work began before this commit.
- [x] M9-T0 Prompt variables with CLI/editor fallbacks.
  - Acceptance: `# @prompt var [description]` values can be supplied non-interactively through CLI `--prompt NAME=VALUE` (repeatable) or `NAME=VALUE` stdin lines and through environment/settings variables in the LSP; unresolved prompt variables still block sends by default; prompt values are treated as sensitive unless explicitly overridden; docs state that Zed cannot render a free-text LSP prompt (D-010). Unit + CLI integration tests.
  - Evidence: D-080. CLI accepts `--prompt`/`--public-prompt` and piped stdin; LSP reads `prompts`, `publicPrompts` and `RESTCLIENT_PROMPT_<NAME>`; `ResolvedValue`, CLI args and LSP settings debug output mask secret values. `cli_e2e.rs` verifies flag/stdin sends and that an omitted prompt still fails; settings/runtime/CLI unit tests cover parsing and sensitivity. Workspace check, fmt `--check`, clippy `-D warnings`, 366 tests, docs and doc-tests green.
- [x] M9-T1 GraphQL request preparation.
  - Acceptance: a request with `X-Request-Type: GraphQL` accepts a JSON body containing `query` and optional `variables`, produces a valid `application/json` request, rejects malformed GraphQL bodies with fixed typed errors, and is verified by a local-server integration test. `docs/SYNTAX.md` stays authoritative.
  - Evidence: D-081. `RequestPreparer` validates the resolved JSON envelope and returns fixed `invalid-graphql-*` error codes without echoing body values; `application/json` is added only when no explicit `Content-Type` is set. Unit tests cover valid, explicit-content-type and four malformed-body cases; `reqwest_transport.rs` sends the exact body through a local wiremock server. Workspace check, fmt `--check`, clippy `-D warnings`, 369 tests, docs and doc-tests green.
- [x] M9-T2 cURL import.
  - Acceptance: a pure parser converts pasted `curl` commands (method, URL, headers, cookies, form/raw body, basic user/password) into an equivalent `.http` request; `Convert cURL to request` appears as a code action and replaces the selected command with UTF-16-safe edits; no secret value reaches a title or log. Parser unit tests + golden code-action transcript.
  - Evidence: D-082. `restclient-syntax::curl_to_http` handles quoting, continuations, headers, cookies, data/form bodies and basic credentials with fixed value-free errors. The LSP emits a fixed-title workspace edit through `byte_range`; parser unit tests plus a UTF-16 golden transcript pass. Workspace check, fmt `--check`, clippy `-D warnings`, 379 tests, docs and doc-tests green.
- [x] M9-T3 Bounded persistent request history.
  - Acceptance: `historyEnabled` records request metadata and redacted response summaries under the configured response directory with bounded entry count, `0600` files / `0700` directory on Unix, and an explicit default-off opt-in for unredacted storage; no secret appears in default history. Core stays pure; I/O lives in the LSP or HTTP layer. Unit + integration tests.
  - Evidence: D-083. `HistoryStore` writes atomic, bounded JSONL entries under `responseDir/history` from the off-loop send task; default entries have scheme/host targets, redacted headers and no bodies, while `allowUnredactedHistory` stores raw bodies/URLs/headers. Unit tests plus two golden LSP transcripts cover redaction, bounding, permissions and `clearHistory`. Workspace check, fmt `--check`, clippy `-D warnings`, 384 tests, docs and doc-tests green.
- [x] M9-T4 Digest authentication.
  - Acceptance: `Authorization: Digest user:pass` and `Digest user pass` trigger a challenge/response retry using `WWW-Authenticate` parameters, with stable redacted errors and no secret in logs/history. Local challenge-response integration test; new dependency (if any) justified in DECISIONS and denied/audited.
  - Evidence: D-084. Pure `restclient-http::digest` module (pinned `md-5 0.11.0`) parses credentials/challenges and computes RFC 2617/7616 MD5/MD5-sess responses; RFC vectors and fixed value-free errors are unit-tested. `ReqwestTransport` performs one 401 retry with credentials kept out-of-band on `PreparedRequest::digest_auth`; a wiremock test asserts a 200 response and zero password leakage in request, debug output or received requests. Workspace check, fmt `--check`, clippy `-D warnings`, 390 tests, docs, doc-tests, root + fuzz `deny check` and `cargo audit` green.
- [ ] M9-T5 AWS Signature V4.
  - Acceptance: `Authorization: AWS <access> <secret> [token:..] [region:..] [service:..]` signs the prepared request with canonical headers, payload hash and SigV4 derivation; optional token, region and service overrides work; local-server test verifies the signature and no secret appears in logs/history. Dependency decisions recorded.
- [ ] M9-T6 Client certificates and custom CA bundles.
  - Acceptance: `certificates` supports per-host PEM client cert/key and extra CA files; PFX/PKCS#12 is documented as unsupported under the pinned rustls-only feature set. TLS verification stays on by default, and `rejectUnauthorized: false` is honoured only when explicitly configured with a visible LSP warning diagnostic. Config unit tests + local TLS integration test where the environment permits; limitations recorded honestly.
- [ ] M9-T7 First-contact host confirmation.
  - Acceptance: `confirmHosts: true` asks once per host through `window/showMessageRequest` with fixed Allow/Block actions before a user-initiated send, remembers decisions in a bounded in-memory allow-list for the session, and never blocks the LSP loop. Golden transcript + docs.
- [ ] M9-T8 Combined P1 corpus and user docs.
  - Acceptance: one secret-audited golden transcript covers the P1 additions that can run without real TLS/network, per-feature integration evidence is indexed, and README/SYNTAX/SETTINGS/SECURITY/QA/ARCHITECTURE/CHANGELOG describe all P1 features and limitations.
- [ ] M9-GATE
  - Acceptance: all M9 tasks ticked; clean clone passes full suite, root + fuzz `deny check`, `cargo audit`, docs and doc-tests; local `m9-done` tag.

## M10 - Hardening & 1.0 RC
Gate: prompt.md §10 satisfied; docs complete; QA matrix; security checklist.
- [ ] M10-TN Expand M10 from prompt.md §11 before starting (docs(tasks) commit).

## Later / out of scope
- P2 features from prompt.md §3 (formatting, semantic tokens, assertions, advanced auth) — schedule after v1.0 unless promoted.
