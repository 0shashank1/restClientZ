# HANDOFF
Updated: 2026-11-27T18:35:00Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: 726cefa (+ uncommitted gate changes)

## Where we are
Milestone: M1 complete (tag `m1-done` being created with the gate commit)   Task: M2-T1 - Span/Position utilities   Status: not started

## What I just did (facts only)
- M1-T1…T7 committed individually (`caae62d`, `8c9a1b0`, `25f4b75`, `0c33f2a`, `b600727`, `1c94915`, `ee3e657`).
- Added two pinned grammars in `extension.toml`: `http` (rest-nvim) and `http_message` (x-amz, for `.httpresp`), with queries in `languages/http/` and `languages/http-response/`.
- Snippets are registered as `snippets/http (rest client).json` because Zed scopes by lowercase language name (D-022); `folds.scm` is deliberately absent because Zed does not support it (D-023).
- Both query suites compile with `tree-sitter-cli 0.25.10` against the pinned grammar checkouts; counts and commands are in `docs/QA.md` §7.
- Moved `M1-T7b` (cross-parser boundary test) into M2 because `restclient-syntax` is empty until M2-T3 (D-025); M2-GATE must not close until it passes.

## Half-finished / uncommitted
- M1-GATE evidence, `CHANGELOG.md`, `docs/ARCHITECTURE.md`, STATE and this HANDOFF are staged for the gate commit.

## Next 3 steps (concrete, in order)
1. Commit the gate (`chore: close M1 gate [M1-GATE]`) and create local tag `m1-done`.
2. Start M2-T1: implement byte↔UTF-16 `Span`/`Position` utilities in `crates/restclient-syntax` with emoji/CRLF tests.
3. Then M2-T2/T3: AST types and the block splitter on `###` with comment/directive lexing.

## Gotchas learned this session
- Zed snippet file stems are language keys: `http (rest client).json`, not `http.json`.
- Zed has no `folds.scm` support (issue #22703); outline/LSP folding ranges instead.
- The rest-nvim grammar parses a response status line only inside a request; raw `.httpresp` needs a wire-message grammar (`http_message`).
- A `#match?` regex such as `^[ \t]*[{[]` is invalid; escape the bracket: `[{\[]`.

## Unverified / assumptions
- WASM build (E0463, target missing locally), `cargo audit` (DB fetch timeout), GitHub Actions execution, Zed dev-extension install and all UI behaviour.
- Zed's `path` grammar field and `scanner.c` compilation were read from Zed source, not exercised in a real extension build.

## Open questions for the human
- OQ-006: real repository URL (placeholder `https://github.com/example/restclientzed` remains in `extension.toml` and `CHANGELOG.md`).
- OQ-007: optional dedicated security contact for `docs/SECURITY.md`.

## State of the build
cargo check: pass  clippy: pass  fmt: pass  tests: 0 passed/0 failed (six targets)  wasm build: fail locally (target missing)  deny: pass  audit: unverified locally  tree-sitter queries: all 8 exercised, exit 0
