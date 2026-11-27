# STATE (keep under 60 lines; overwrite fields, don't append history)
Last updated: 2026-11-27T20:59:16Z by OpenCode Agent
Current milestone: M4 - HTTP executor + CLI send (M0-M3 complete; tags `m0-done`…`m3-done`)
Current task: M4-T5 - Request preparation (done; next M4-T6)
Last green commit: current HEAD (M4-T5; verified before the commit)
Baseline: green for all locally runnable checks; wasm + Zed UI + nightly fuzz smoke unverified locally

## Current task plan (M4-T5, all done)
- Added `restclient-http::prepare`: `RequestPreparer` maps `ast::RequestBlock` + `Resolver` into `PreparedSend` (`PreparedRequest` + directive-adjusted `SendOptions`).
- URL, header and body templates are interpolated through the pure resolver; unresolved variables become `PrepareError::Resolve` with byte spans, honouring `UnresolvedPolicy`.
- Basic auth accepts `user:pass` and `user pass`; Bearer is passed through unchanged. Form fields are percent-encoded; multipart parts use CRLF and default `Content-Type` headers are added when absent.
- File includes are read through an injectable `FileReader`, canonicalized, confined to the injected workspace root and rejected when any path component is a symlink; `<@` decodes UTF-8/latin1 before interpolation (D-050).
- Added 13 unit tests and `PreparedRequest::body_text`; updated TASKS/DECISIONS/ARCHITECTURE/CHANGELOG/SECURITY/SYNTAX/SETTINGS.

## Completed milestones / tasks
- M0/M1/M2/M3 gates: done, tagged `m0-done`, `m1-done`, `m2-done`, `m3-done`.
- M4-T0 `47448e2`, T1 `fb22e67`, T2 `d06f11b`, T3 `ef911a3`, T4 `b348538`, T5 is current HEAD.
- Next: M4-T6 — response formatting and `.httpresp` serialization.

## Last verification (actual results, 2026-11-28, M4-T5)
- `cargo check --workspace --all-targets` → clean.
- `cargo fmt --all -- --check` → clean.
- `cargo clippy --workspace --all-targets -- -D warnings` → clean.
- `cargo test --workspace` → 0 failed (54 core unit + 4 core proptest + 31 http unit + 11 http integration + 64 syntax + 3 snapshot + 2 syntax proptest + 1 boundary).
- `cargo doc --workspace --no-deps` → clean.
- `cargo test --workspace --doc` → green (pre-existing cdylib doc-test warning for `restclient-ext` only).
- `cargo deny check` and `cargo deny --manifest-path fuzz/Cargo.toml check` → advisories/bans/licenses/sources ok (pre-existing allow-list warnings only).
- `cargo audit` → 1571 advisories, 271 locked crates, no vulnerabilities.

## Blockers
- None for local Rust checks. Nightly fuzz smoke cannot run locally (no rustup/nightly/cargo-fuzz/C++ compiler); CI covers it.

## Unverified
- WASM build (`wasm32-wasip2` target missing), Zed dev-extension install/UI behaviour, GitHub Actions execution.
- `allowExternalFiles` is documented but not wired; file includes currently reject every workspace escape.

## Notes for next agent
- `SendOptions` and `PreparedSend` are `#[non_exhaustive]`; use `with_*` builders from other crates.
- `Body` is `#[non_exhaustive]`; match it with a `_ => PrepareError::UnsupportedBody` arm. `PreparedRequest::body_text()` returns `String`.
- Test modules with `expect()`/`panic!` need explicit `#[allow(...)]`; clone request blocks out of documents when returning them from test helpers.
- fmt/clippy: `/tmp/opencode/rust-tools/usr/bin`; cargo-deny: `/tmp/opencode/cargo-deny/cargo-deny-0.22.2-x86_64-unknown-linux-musl`; cargo-audit: `/tmp/opencode/cargo-audit/cargo-audit-x86_64-unknown-linux-musl-v0.23.0`.
- Language name must be exactly `HTTP (REST Client)` (D-004); repository URL is still a placeholder (OQ-006).
