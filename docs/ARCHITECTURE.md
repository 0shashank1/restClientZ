# ARCHITECTURE (living document)

Derived from `prompt.md`. This file tracks the code as it exists, not only as planned.
Last updated: 2026-11-28T05:40:00Z (M3-GATE: core variables, resolver and robustness tests complete).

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

## Current implementation status (M0–M5 complete; M6+ pending)
- Root package `restclient-ext` is a `cdylib`; `src/lib.rs` implements `zed::Extension::new` and `language_server_command`.
- `language_server_command` resolves `LspSettings::for_worktree(...).binary.path` → `worktree.which("restclient-lsp")` → error. Automatic download is M7.
- `extension.toml`: id `rest-client`, language server `restclient-lsp` bound to `HTTP (REST Client)`. Two pinned grammars: `http` (rest-nvim) for requests and `http_message` (x-amz, with `path = "http_message"`) for saved responses (D-024).
- `languages/http/`: config plus highlights, injections, outline, runnables, brackets and indents queries. Outline/runnables anchor on `###` separators (D-017); body injections select JSON/XML/GraphQL by Content-Type (D-020).
- `languages/http-response/`: config plus highlights and JSON/HTML/XML injections for `.httpresp` documents (D-024).
- `snippets/http (rest client).json` is registered via `extension.toml` `snippets`; the filename matches Zed's lowercase-language-name scope (D-022).
- No `folds.scm`: Zed does not load it; folding is planned via outline items and LSP `foldingRangeProvider` (D-023).
- All queries were compiled and exercised with `tree-sitter-cli 0.25.10` against the pinned grammar checkouts; exact commands and capture counts are in `docs/QA.md` §7.
- `restclient-syntax` now provides spans, AST types, block/request-line/header/body parsing, template escaping, file variables, `parse_document`/`parse_document_with_diagnostics` and byte-span syntax diagnostics (D-026…D-032); it does not resolve variables or perform I/O. The resolver arrived in M3; the HTTP engine arrives in M4.
- Cross-parser boundary agreement (M1-T7b) is verified by a tree-sitter-derived golden row file and an integration test that compares it with `split_blocks`/`parse_document_with_diagnostics` (D-033/D-025).
- Fixture `insta` snapshots cover the full `ParseResult`, including an invalid fixture (M2-T8a; D-034). `proptest` properties cover panic-free parsing and span invariants over generated inputs (M2-T8b; D-036). An independent `fuzz/` workspace carries a libFuzzer `parse_document` target with the same span assertions (M2-T8c; D-037); its lockfile and corpus are untracked. Criterion benchmarks time the same parser on generated 1k/10k-line documents (M2-T9; D-038).
- M3-T7 adds four resolver `proptest` invariants (256 cases each) and a second independent libFuzzer target, `variable_interpolation`, covering template interpolation plus JSONPath/XPath selectors against fixed stores (D-047). CI's existing target-discovery loop runs both fuzz targets; `deny.toml` explicitly allows `BSD-3-Clause` for `encoding_rs` reached through `xmloxide`.
- `restclient-core` now holds pure `ResolvedValue`, sensitivity/masking primitives and typed `ResolveError` values (M3-T1; D-039), plus `Environment`, `EnvironmentSet` and first-wins `merge_layers` (M3-T2; D-040), and an on-demand file-variable `Resolver` with cycle detection and a depth limit (M3-T3; D-041), plus pure system-variable formatting behind a `SystemProvider` trait (M3-T4; D-042), and immutable request/response snapshots in a bounded FIFO `ResponseStore` (M3-T5a; D-043). Request-variable expressions (`{{login.response.body.$.token}}`, headers, status and whole bodies) parse into pure values and resolve lazily against the store, with pinned `serde_json_path` for JSON bodies (M3-T5b; D-044) and pinned `xmloxide` with default features off for XPath 1.0 XML selectors such as `//item/@id` (M3-T5c; D-045). A unified `Resolver` applies prompt → request-variable expression → file variable → active environment → `$shared` → system precedence, keeps `resolve` strict for diagnostics, and uses `UnresolvedPolicy` (`block` error / `warn` empty substitution) only during interpolation while preserving sensitivity (M3-T6; D-046). Environment loaders and system-variable I/O remain in the LSP; core takes data through pure inputs/providers.
- `restclient-http` now owns pure request/response data types, typed send errors, a `cookie_store`-backed `CookieJar` (M4-T2; D-048), the object-safe async `Transport` seam with a scripted mock, cooperative `CancellationToken` support and shared body truncation (M4-T3), and the native `ReqwestTransport` (M4-T4; D-048/D-049). The native transport uses reqwest 0.13.5 with `rustls-no-provider` + a one-time `ring` provider (no OpenSSL), gzip/brotli/deflate decompression, streamed body caps, explicit proxy/exclusion policy, redirect following, connect/total/read timeouts and a shared cookie jar. `RawResponse.url` is the final URL after redirects. `RequestPreparer` (M4-T5; D-050) maps an AST request plus a pure `Resolver` into `PreparedSend`: interpolated URL/headers/body, Basic/Bearer auth, form/multipart bodies, directive-adjusted `SendOptions`, typed unresolved spans and canonicalized file includes read through an injectable `FileReader` that rejects workspace escapes and symlinks. `allowExternalFiles` is not wired yet. Response presentation (M4-T6; D-051) is shared here: `ResponseFormat` (`pretty`/`raw`/`json`), `format_response`, `format_response_with_name` and `format_httpresp` emit the `prompt.md` §4 layout with redacted headers, pretty JSON and summaries for binary/image bodies; snapshots lock the output. `to_curl` (M4-T7; D-052) shares deterministic, secret-redacted copy-as-cURL generation with the CLI and future LSP. `restclient-cli` (M4-T8; D-053) is now a real binary: `clap` argument parsing lives in `cli.rs`, settings/environment loading in `settings.rs`, I/O-backed system variables in `runtime.rs`, and all four commands in `commands.rs`. Commands return an `ExitCode` instead of exiting so `main.rs` owns termination; request selection maps Zed's 1-based `$ZED_ROW` to a byte span via `LineIndex`. `crates/restclient-cli/tests/cli_e2e.rs` spawns the binary against wiremock to lock argv, output and exit-code behaviour end to end. M4-GATE is closed with a clean-clone full-suite record in `docs/TASKS.md`.
- `restclient-lsp` is now a library plus stdio binary built on the pinned `tower-lsp-server 0.23.0` / `ls-types 0.0.6` stack (D-054). The M5 skeleton implements `initialize`/`shutdown`, advertises only incremental sync, document symbols and folding, and writes all `tracing` output to stderr via `RESTCLIENT_LOG` (default `info`); stdout remains protocol-only. `DocumentStore` keeps versioned, concurrency-safe text with in-order full/incremental edits, and `DocumentSnapshot` exposes text plus a cloned `LineIndex` so all byte↔UTF-16 mapping goes through the shared helper (D-026). A single diagnostics worker coalesces change events over a 150 ms debounce, drops stale versions, clears on close, and maps syntax plus strict-resolver errors to fixed, value-free messages (D-055); settings-backed environments and system providers are not wired yet, so those cases are skipped rather than falsely reported. Document symbols emit one `SymbolKind::METHOD` per request, named from `# @name` or `METHOD /path`, with full/selection ranges converted through `LineIndex`; variable expressions are shown as text, never resolved values. Folding ranges come from `split_blocks`: one range per `###` block from its separator line to the last non-blank line, excluding trailing blanks and regions without a separator. `crates/restclient-lsp/tests/common/mod.rs` frames LSP JSON-RPC over `tokio::io::duplex` so transcripts exercise the real server in-process; initialize/shutdown, diagnostics publish/clear, full sync→diagnostics→symbols→folding→shutdown, and malformed-message transcripts pass. A separate subprocess transcript verifies that logs go only to stderr and stdout stays protocol-only (D-056 records the upstream behavior after a malformed frame). M6-T1 adds `settings.rs`: typed `Settings` for every §5.4 key, secret-masking `Debug`, a shared `SettingsStore` with a precomputed `EnvironmentSet`, workspace-root capture from `initialize`, and a background `workspace/configuration` fetch that never blocks the message loop (D-057). M6-T2 adds `execution.rs`: an `ExecutionService` over the injected `Transport` seam with per-id cancellation tokens, a bounded record FIFO and value-free typed errors; handlers spawn sends rather than blocking the loop (D-058).
- CI has jobs for lint, tests (3 OS), MSRV, wasm, docs, fuzz smoke and coverage; audit/deny run in a separate scheduled workflow.
- `deny.toml` allow-list covers the pinned dependency graph; root and fuzz `cargo deny check` both pass locally.

## Response presentation (planned, prompt.md §4)
`document` (`.httpresp` + `window/showDocument`) → `message` → `terminal` (CLI via runnables). No webview is possible in Zed extensions.

## Verification of this document
Each milestone gate must confirm this file matches the code; differences must be fixed in the same commit.
