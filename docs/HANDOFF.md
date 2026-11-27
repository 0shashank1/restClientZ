# HANDOFF
Updated: 2026-11-27T21:12:54Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: current HEAD (M4-T7)

## Where we are
Milestone: M4 - HTTP executor + CLI send   Task: M4-T7 - Copy-as-cURL generation   Status: done
M0-M3 gates are closed with local tags; M4 tasks T0-T7 are ticked. Next step is M4-T8.

## What I just did (facts only)
- Added `crates/restclient-http/src/curl.rs` with public `to_curl(&PreparedRequest)`; re-exported from `lib.rs`.
- Output is deterministic: explicit method, single-quoted URL, source-order `-H` headers, `--data-binary` bodies and ` \\\n` line continuations.
- Redacts sensitive headers via core rules, URL passwords and secret-looking query fields via `url::Url`, and sensitive JSON object fields and form fields via `Sensitivity::from_name`.
- Binary bodies use Bash/Zsh `$'...'` byte escapes; shell single quotes are escaped as `'\\''`.
- Added 1 unit test, 3 integration tests and 4 insta snapshots under `crates/restclient-http/tests/snapshots/`; recorded D-052 and updated TASKS/STATE/ARCHITECTURE/CHANGELOG.
- Full local verification is green (check, fmt, clippy, tests, docs, doc-tests, root + fuzz deny, audit).

## Half-finished / uncommitted
- None after the M4-T7 commit; the tree is clean.

## Next 3 steps (concrete, in order)
1. M4-T8: build the clap CLI (`send`/`curl`/`check`/`envs`), environment loading, formatter wiring and documented exit codes.
2. M4-T9: add CLI end-to-end tests against a local server, including tasks.json-style invocation.
3. M4-GATE: full clean verification, CHANGELOG/ARCHITECTURE refresh and local `m4-done` tag.

## Gotchas learned this session
- `url::Url::query_pairs_mut()` requires dropping/scoping the builder before reading the URL again.
- `Url` percent-decodes then re-encodes query pairs, so spaces become `+`; snapshots lock this canonical form.
- `format!("{name}={MASK}")` is safe from `clippy::format_push_string`; use integer hex nibbles instead of `format!("\\x{byte:02x}")` inside a loop.
- CURL redaction is structural; opaque bodies and multipart parts are not reparsed, so callers must avoid logging raw requests.
- Snapshots were accepted with `INSTA_UPDATE=always cargo test -p restclient-http --test curl`.

## Unverified / assumptions
- `allowExternalFiles` is documented but not wired yet; the preparer rejects all workspace escapes.
- Proxy used against a real proxy server and TLS against a real remote endpoint: only local wiremock coverage.
- 60-second nightly fuzz smoke, WASM build, Zed UI and GitHub Actions execution remain CI-only locally.

## Open questions for the human
- OQ-006: real repository URL (placeholder remains before publishing).
- OQ-007: optional dedicated security contact for `docs/SECURITY.md`.

## State of the build
cargo check: pass  clippy: pass  fmt: pass  tests: workspace suite green (54 core unit + 4 core proptest + 35 http unit + 11 transport integration + 5 format integration + 3 curl integration + 64 syntax + 3 snapshot + 2 syntax proptest + 1 boundary)  wasm build: fail locally (target missing)  deny: pass (root + fuzz)  audit: pass (271 locked crates)  fuzz smoke: CI only
