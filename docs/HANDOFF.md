# HANDOFF
Updated: 2026-11-27T20:59:16Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: current HEAD (M4-T5)

## Where we are
Milestone: M4 - HTTP executor + CLI send   Task: M4-T5 - Request preparation   Status: done
M0-M3 gates are closed with local tags; M4 tasks T0-T5 are ticked. Next step is M4-T6.

## What I just did (facts only)
- Added `crates/restclient-http/src/prepare.rs` with `RequestPreparer`, `PreparedSend`, `PrepareError`, `FileReader`/`FsFileReader` and 13 unit tests; re-exported them from `lib.rs`.
- Templates in URL/headers/body resolve through `restclient_core::Resolver`; unresolved names produce typed errors with byte spans and warn-policy substitution is covered.
- Basic auth encodes `user:pass` and `user pass`; Bearer is unchanged; form bodies are percent-encoded and multipart bodies use CRLF and resolve part templates/headers.
- File includes are canonicalized against the injected workspace root, reject escapes and symlinks, and support raw bytes, `<@` UTF-8 and `<@latin1` variable processing.
- `# @no-redirect` / `# @no-cookie-jar` now adjust `SendOptions`; request names are preserved. Added `PreparedRequest::body_text()` and dependency edges to `restclient-syntax`, `base64` and `percent-encoding`.
- Recorded D-050 and updated TASKS/STATE/ARCHITECTURE/CHANGELOG/SECURITY/SYNTAX/SETTINGS; full local verification is green.

## Half-finished / uncommitted
- None after the M4-T5 commit; the tree is clean.

## Next 3 steps (concrete, in order)
1. M4-T6: add response formatting (`pretty`/`raw`/`json`), sensitive header redaction, binary/image summaries and `.httpresp` serialization with insta snapshots.
2. M4-T7: generate deterministic copy-as-cURL strings from `PreparedRequest` with secret redaction; share the library function with the CLI.
3. M4-T8: build the clap CLI (`send`/`curl`/`check`/`envs`) and loading of settings/environments.

## Gotchas learned this session
- `restclient_syntax::Body` is `#[non_exhaustive]`; a wildcard match arm is required in downstream crates.
- `Resolver::resolve_template` returns `ResolvedValue`; call `.text()` to obtain the interpolatable string.
- Test helpers cannot return a `RequestBlock` borrowed from a local `Document`; clone the block first.
- Multipart raw parts need CRLF normalization and trailing-CRLF trimming, otherwise the final boundary is duplicated by a blank line.
- Empty `Authorization: Basic ` is trimmed by the parser, so the invalid-credentials fixture uses a variable resolving to `""`.

## Unverified / assumptions
- `allowExternalFiles` is documented but not wired yet; the preparer rejects all workspace escapes.
- Proxy used against a real proxy server and TLS against a real remote endpoint: only local wiremock coverage.
- 60-second nightly fuzz smoke, WASM build, Zed UI and GitHub Actions execution remain CI-only locally.

## Open questions for the human
- OQ-006: real repository URL (placeholder remains before publishing).
- OQ-007: optional dedicated security contact for `docs/SECURITY.md`.

## State of the build
cargo check: pass  clippy: pass  fmt: pass  tests: workspace suite green (54 core unit + 4 core proptest + 31 http unit + 11 http integration + 64 syntax + 3 snapshot + 2 syntax proptest + 1 boundary)  wasm build: fail locally (target missing)  deny: pass (root + fuzz)  audit: pass (271 locked crates)  fuzz smoke: CI only
