# QA

Manual quality-assurance checklist.

> **Status:** M8 editor features and execution are implemented in the language server; manual Zed UI checks remain to be signed off. Record the milestone and platform when you execute each row. Automated checks are in `.github/workflows/` (`ci.yml`, `audit.yml`).

## How to use this checklist

For each row, record `platform`, `Zed version`, `commit`, and `pass/fail` with a short note. Run the whole sheet on macOS, Linux and Windows before a release candidate. Failed rows should be linked to a task in `docs/TASKS.md`.

---

## 1. Installation

| # | Check | Expected result | Status |
|---|---|---|---|
| 1.1 | `cargo install --path crates/restclient-lsp` on a clean machine | `restclient-lsp` builds and is on `PATH` | not run |
| 1.2 | `cargo install --path crates/restclient-cli` | `restclient` builds and `--help` works | not run |
| 1.3 | Zed → Extensions → **Install Dev Extension** → select repository root | Extension installs; shown as "Overridden by dev extension" if published version exists | not run |
| 1.4 | Open a `.http` file | Language is `HTTP (REST Client)`; syntax highlighting active | not run |
| 1.5 | Remove `restclient-lsp` from `PATH`, set `binary.path`, reload | LSP starts from the configured path (M0 behaviour) | not run |
| 1.6 | Fresh machine, no LSP installed, M7 build | Extension downloads and verifies the LSP binary automatically | not run (M7) |

## 2. Editor features

| # | Check | Expected result | Status |
|---|---|---|---|
| 2.1 | Open a file with several `###` blocks | One symbol per request in the Outline panel | not run |
| 2.2 | Place cursor in a request; inspect gutter | ▶ runnable appears per request (`runnables.scm`) | not run |
| 2.3 | Set `"code_lens": "on"` and reload | `Send Request` / `Copy as cURL` lenses appear above requests | not run |
| 2.4 | Set `"code_lens": "menu"` | Same commands available from the code-action menu | not run |
| 2.5 | Leave `code_lens` off | Runnables and code actions still work | not run |
| 2.6 | Type an unresolved `{{var}}` | Diagnostic appears; request is blocked by default | not run |
| 2.7 | Create two requests with the same `# @name` | Duplicate-name diagnostic | not run |
| 2.8 | Reference an unexecuted request variable | `NotYetExecuted` diagnostic with a "Run first" quick fix | not run |
| 2.9 | Trigger completion after `{`, `$`, `.`, `:`, space | Methods, headers, variables offered | not run |
| 2.10 | Hover a sensitive variable | Value is masked | not run |
| 2.11 | Fold a request block | Only the folded block collapses | not run |
| 2.12 | Open the code-action menu on a request | Send, Copy as cURL, Cancel and Open Last Response appear | not run |
| 2.13 | Configure two environments and open the code-action menu | One `Switch environment → <name>` action per environment, with no values | not run |
| 2.14 | Select a header value and choose Extract to file variable | New file variable is declared and the selection becomes `{{name}}` | not run |
| 2.15 | Inspect code-action responses with secrets configured | No secret value appears in any title, argument or edit other than the deliberate selection | not run |
| 2.16 | Run `restclient.switchEnvironment` with a configured name | Active environment changes without reload; no value appears in the result | not run |
| 2.17 | Run `restclient.clearCookies` and `restclient.clearHistory` | Both return `{"cleared": true}`; cached records are gone | not run |
| 2.18 | Run switch with an unknown name or stale arguments | Fixed `-32602` error contains no rejected value | not run |
| 2.19 | In a Zed version that surfaces LSP requests, trigger completion, hover and go-to-definition | Features appear; hover masks secrets; navigation payloads carry names/ranges only | not run (Zed-dependent) |
| 2.20 | Add `# @env prod` to a request | Directive is parsed but does not change the active environment; use settings, a code action or the command | known limitation (D-078) |

## 3. Sending and responses

| # | Check | Expected result | Status |
|---|---|---|---|
| 3.1 | Click ▶ on a GET request | `.httpresp` document opens with status, timing, size, headers, pretty body | not run |
| 3.2 | Send a POST with JSON body | Server receives the body; response pretty-printed | not run |
| 3.3 | Use `{{login.response.body.$.token}}` after running `login` | Value resolves from the stored response | not run |
| 3.4 | Toggle `# @no-redirect` | Redirect not followed | not run |
| 3.5 | Toggle `# @no-cookie-jar` | Cookie jar not read/written | not run |
| 3.6 | Use `< ./file`, `<@ ./file`, `<@latin1 ./file` | Correct file bytes/processing | not run |
| 3.7 | Send a binary/image response | Saved to file; text summary shown, no binary dump | not run |
| 3.8 | Set `presentation` to `message` | Summary + path shown, no auto-open | not run |
| 3.9 | Set `presentation` to `terminal` | CLI task prints formatted response in Zed terminal | not run |
| 3.10 | Cancel an in-flight request | `restclient.cancel` stops it; progress ends | not run |
| 3.11 | Send all requests | Each opens a response; ordering sensible | not run |
| 3.12 | Rotate responses | Only the last `maxResponses` remain | not run |

## 4. CLI

| # | Command | Expected result | Status |
|---|---|---|---|
| 4.1 | `restclient send demo.http --line 7` | Response printed | not run |
| 4.2 | `restclient send demo.http --name login --env dev --format json` | Named request with environment, JSON output | not run |
| 4.3 | `restclient send demo.http --all --output out/` | One file per response | not run |
| 4.4 | `restclient curl demo.http --line 7` | cURL command on stdout | not run |
| 4.5 | `restclient check demo.http` (valid) | Exit 0 | not run |
| 4.6 | `restclient check broken.http` (syntax error) | Exit nonzero with diagnostics | not run |
| 4.7 | `restclient envs` | Lists `$shared` and named environments | not run |
| 4.8 | `restclient send ... --fail-on-http-error` | Nonzero exit on 4xx/5xx | not run |

## 5. Security spot checks

| # | Check | Expected result | Status |
|---|---|---|---|
| 5.1 | Send a request with `Authorization` and open the response/history | Header redacted | not run |
| 5.2 | Inspect Zed LSP log after a secret-bearing request | No secret present | not run |
| 5.3 | Include `../../etc/passwd` via `<` | Rejected unless `allowExternalFiles = true` | not run |
| 5.4 | Include a symlink pointing outside the workspace | Rejected | not run |
| 5.5 | Disable TLS verification for a host | Warning diagnostic shown | not run |
| 5.6 | Check `.restclient/responses/` permissions on Unix | Directories `0700`, files `0600` | automated in M9-T3 tests |
| 5.7 | Confirm no telemetry/network calls other than user requests and release downloads | None observed | not run |
| 5.8 | Send with secret URL/header/body and inspect default persistent history | No secret stored; opt-in required for raw data | automated in M9-T3 tests |

## 6. Platform matrix

| Platform | Install | Highlight/outline | Runnable | Lens | Send | Response doc | CLI | Signed-off by |
|---|---|---|---|---|---|---|---|---|
| macOS | ☐ | ☐ | ☐ | ☐ | ☐ | ☐ | ☐ | |
| Linux | ☐ | ☐ | ☐ | ☐ | ☐ | ☐ | ☐ | |
| Windows | ☐ | ☐ | ☐ | ☐ | ☐ | ☐ | ☐ | |

## 7. Automated suite reference

Run from the repository root before signing off:

```sh
cargo check --workspace --all-targets
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo doc --workspace --no-deps
cargo deny check
cargo audit
cargo build --release --target wasm32-wasip2 -p restclient-ext
```

### Query regression check (needs tree-sitter-cli and the pinned grammar)

The tree-sitter queries can be compiled and exercised without Zed. From a checkout of `rest-nvim/tree-sitter-http` at `e061995f0caf2fa30f68fa1fdf2c08bcbd4629a8` (which has `src/parser.c` checked in):

```sh
for q in highlights outline runnables injections indents; do
  tree-sitter query "$REPO/languages/http/$q.scm" "$REPO/tests/fixtures/http/queries.http"
done
tree-sitter query "$REPO/languages/http/brackets.scm" "$REPO/tests/fixtures/http/variables.http"
```

Expected on 2026-11-27: exit 0 for all six queries; 38, 10, 10, 12 and 10 captures on `queries.http`, and 6 captures on `variables.http` (D-021/D-023). This checks query syntax and matching against the fixture; it does not replace the manual Zed checks in section 2.

### Cross-parser boundary regression (M1-T7b)

From the same pinned `http` grammar checkout, the `@run` rows of `runnables.scm` can be captured as golden data for the Rust parser test:

```sh
for f in queries variables; do
  printf '%s.http ' "$f"
  tree-sitter query "$REPO/languages/http/runnables.scm" "$REPO/tests/fixtures/http/$f.http" \
    | grep 'capture: 0 - run' \
    | sed -E 's/.*start: \(([0-9]+),.*/\1/' \
    | paste -sd' ' -
done
```

Expected on 2026-11-27: `queries.http 0 8 17 25 28` and `variables.http 0`, matching `tests/fixtures/http/parser-boundaries.txt`. The committed rows were diffed against live tree-sitter-cli 0.25.10 output. Then run:

```sh
cargo test -p restclient-syntax --test request_boundaries
```

That test compares the tree-sitter-derived rows with both `split_blocks` and `parse_document_with_diagnostics` request spans (M1-T7b; D-033). It needs no tree-sitter binary at runtime.

### Parser snapshots (M2-T8a)

`insta` snapshots cover the full `ParseResult` for `queries.http`, `variables.http` and `tests/fixtures/http/diagnostics.http`. Normal `cargo test --workspace` verifies them; regenerate intentionally with:

```sh
INSTA_UPDATE=always cargo test -p restclient-syntax --test fixture_snapshots
```

Review the resulting `.snap` files before committing. Diagnostic output is grouped by check rather than strictly sorted by span, so callers should sort by `Diagnostic::span` if source order matters (D-035).

### Parser properties (M2-T8b)

`cargo test -p restclient-syntax --test parser_properties` runs 256 cases each of syntax-like and arbitrary Unicode strings. It recursively checks that all AST, line and diagnostic spans are ordered, inside the source and on UTF-8 boundaries (D-036). Failures shrink to minimal inputs suitable for a unit regression test.

### Resolver properties (M3-T7)

`cargo test -p restclient-core --test resolver_properties` runs 256 cases each for arbitrary interpolation, cyclic dependency graphs and sensitive/public environment values (D-047). Successful resolutions must satisfy the mask invariant; cycles must terminate in `Cycle`/`RecursionLimit` even in `warn` mode.

### Fuzz smoke (M2-T8c, M3-T7)

The `fuzz/` crate is an independent workspace so nightly sanitizer builds never enter the stable verification loop. Requires nightly, `cargo-fuzz`, and a C++ compiler:

```sh
cargo install cargo-fuzz --locked
cargo +nightly fuzz run parse_document -- -max_total_time=60
cargo +nightly fuzz run variable_interpolation -- -max_total_time=60
```

`parse_document` rejects invalid UTF-8, then applies the same span assertions as the property tests (D-037). `variable_interpolation` uses its first byte to choose template interpolation, a JSONPath selector or an XPath selector, then checks span bounds, mask invariants and non-empty typed diagnostics (D-047). Crashes and corpus inputs land in `fuzz/artifacts/` and `fuzz/corpus/`, both gitignored. Locally only type-checking was possible (no nightly, `cargo-fuzz` or C++ compiler); the 60-second smoke is delegated to the CI `fuzz-smoke` job. Check the fuzz crate's own lockfile with `cargo deny --manifest-path fuzz/Cargo.toml check`.

### Parser throughput (M2-T9)

`crates/restclient-syntax/benches/parse_bench.rs` generates documents from a seven-line request block (with templates, headers and a JSON body) and times `parse_document_with_diagnostics` for 1k and 10k lines (D-038):

```sh
cargo bench -p restclient-syntax --bench parse_bench
```

Baseline on 2026-11-27 (local release build, 10 samples, 1 s measurement): `parse_document_1k_lines` 434 µs (budget < 1 ms) and `parse_document_10k_lines` 4.38 ms (budget < 15 ms). Numbers are machine-dependent; a >20% regression needs a DECISIONS entry. Use `--sample-size 10 --measurement-time 1 --warm-up-time 1` for a quick local smoke.

### M8 editor corpus and completion latency (M8-T7)

The combined secret-leak transcript and the 5k-line completion benchmark run without Zed or network access:

```sh
cargo test -p restclient-lsp --test m8_corpus
cargo bench -p restclient-lsp --bench completion_bench -- --sample-size 10 --measurement-time 1 --warm-up-time 1
```

`m8_corpus.rs` covers completion → hover → definition/references/prepareRename/rename → codeActions → executeCommand in one server session. Baseline on 2026-11-28 (local release build, 10 samples, 1 s measurement): `completion_5k_lines` 198.12 µs mean and `completion_5k_lines_p95` 173.58 µs, against the M8-T2 baseline of ~204 µs/~180 µs. Budget is p95 < 20 ms; this run shows no >20% regression. Debug-mode p95 is slower (~777 µs) and is not the release baseline.

Saved response documents use a second grammar. From a checkout of `x-amz/tree-sitter-http` at `277c2b10257f06f272e5d647acfb19f5b3ef4f4e`, in its `http_message/` directory (D-024):

```sh
for f in response response-sniffed; do
  for q in highlights injections; do
    tree-sitter query "$REPO/languages/http-response/$q.scm" "$REPO/tests/fixtures/http/$f.httpresp"
  done
done
```

Expected on 2026-11-27: exit 0 for all four runs; `response.httpresp` yields 12 highlight and 2 injection captures, `response-sniffed.httpresp` yields 6 and 2. The second fixture checks the no-Content-Type sniffing path.

See `docs/STATE.md` for checks that could not be run in a given environment; never mark them as passed without evidence.
