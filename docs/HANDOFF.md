# HANDOFF
Updated: 2026-11-28T19:30:00Z  |  By: OpenCode Agent (OpenCode CLI)  |  Commit: M9-T4 tree

## Where we are
Milestone: M9 - P1 features   Task: M9-T5 - AWS Signature V4   Status: not started
M0-M8 gates are closed and tagged locally (`m0-done`…`m8-done`); M9-T0/T1/T2/T3 are committed. Nothing has been pushed.

## What I just did (facts only)
- M9-T4 adds `restclient-http::digest`, a pure RFC 2617/7616 MD5/MD5-sess module with credential/challenge parsing and fixed value-free errors, backed by pinned `md-5 0.11.0` (D-084).
- `RequestPreparer` now recognises `Authorization: Digest user:pass` and `Digest user pass`; credentials are stored out-of-band on `PreparedRequest::digest_auth`, never as an `Authorization` header, and are redacted in `Debug`/`redacted()`.
- `ReqwestTransport` performs one 401 → challenge → retry cycle with a digest `Authorization` header while the body/method/options stay identical; a second 401 is returned as a normal response.
- `SendErrorKind::Auth` and `SendError::Auth { reason: &'static str }` were added to the typed error taxonomy.
- Two RFC digest vectors, preparation/redaction units and a wiremock challenge-response test assert no password appears in prepared requests, debug output, received requests or docs.
- SYNTAX, ARCHITECTURE, CHANGELOG, DECISIONS, TASKS, STATE and HANDOFF document the feature. Workspace check, fmt `--check`, clippy `-D warnings`, 390 tests, docs, doc-tests, root + fuzz `deny check` and `cargo audit` are green. Logs: `target/agent-logs/m9-t4-*`.

## Half-finished / uncommitted
- The M9-T4 tree is being committed as one task; no implementation work is in progress.

## Next 3 steps (concrete, in order)
1. Inspect `prepare.rs`, `model.rs`, `reqwest_transport.rs` and `error.rs` for the AWS SigV4 credential/challenge seam; decide how to carry access/secret/token/region/service out-of-band.
2. Implement a pure SigV4 canonical-request/string-to-sign/signing-key module, verify any HMAC/SHA-256 dependency facts, pin it and record the choice in DECISIONS.
3. Add published AWS SigV4 vectors plus a wiremock signature-verification test, run full verification (including deny/audit) and commit M9-T5.

## Gotchas learned this session
- `cargo fmt`/`cargo clippy` are not on the default PATH; export `/tmp/opencode/rust-tools/usr/bin` first.
- Clippy pedantic rejects iterator `format!().collect()` and `digest.iter()`; use `std::fmt::Write` with `let _ = write!(...)` and `for byte in &digest` (the same pattern as `restclient-core::system`).
- `auth_error` must take `&DigestError` to satisfy `needless_pass_by_value`; `Ok(None) => {}` avoids `needless_continue`.
- `wiremock::Request` does not implement `Serialize`; use `format!("{received:?}")` to audit received headers for secrets.
- `cargo-deny` needs `--manifest-path` before `check`; `cargo-audit` is invoked as `cargo-audit audit` when calling the binary directly.

## Unverified / assumptions
- WASM build (`wasm32-wasip2` target missing), Zed dev-extension install/UI, GitHub Actions execution, `cross` and a real release download remain CI-only.
- Nightly fuzz smoke (no nightly/cargo-fuzz/C++ compiler locally); real proxy/TLS endpoints.
- OQ-006: automatic install still uses the placeholder repository `example/restclientzed`; PATH/`binary.path` overrides work.
- OQ-007: optional dedicated security contact for `docs/SECURITY.md`.

## Open questions for the human
- OQ-006: real repository URL placeholder blocks automatic LSP download.
- OQ-007: optional dedicated security contact for `docs/SECURITY.md`.

## State of the build
cargo check: pass  clippy: pass  fmt: pass  tests: 390 passed, 0 failed  docs/doc-tests: pass  wasm build: not run locally  deny/audit: root+fuzz green with md-5 0.11.0  fuzz smoke: CI only
