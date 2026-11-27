# STATE (keep under 60 lines; overwrite fields, don't append history)
Last updated: 2026-11-28T06:00:00Z by OpenCode Agent
Current milestone: M4 - HTTP executor + CLI send (M0-M3 complete; tags `m0-done`…`m3-done`)
Current task: M4-T1 - Verify and pin HTTP/CLI dependencies (done; next M4-T2)
Last green commit: current HEAD (M4-T1; verified before the commit)
Baseline: green for all locally runnable checks; wasm + Zed UI + nightly fuzz smoke unverified locally

## Current task plan (M4-T1, all done)
- Verified exact versions, MSRVs and licences for reqwest, rustls/ring, clap, cookie_store, async-trait, base64, http, url, futures-util, percent-encoding and wiremock from crates.io.
- Pinned them in `[workspace.dependencies]`, selecting reqwest `rustls-no-provider` + rustls `ring` to avoid aws-lc-rs/CMake/C++ locally; extended tokio with `fs`/`io-util`/`net`.
- Added `ISC` to `deny.toml` for `ring`; recorded the rationale and verified APIs in D-048.
- `cargo check`, fmt, clippy `-D warnings`, root `deny check` and `cargo audit` are green. Lockfile will gain these crates when M4 code first uses them.

## Completed milestones / tasks
- M0/M1/M2/M3 gates: done, tagged `m0-done`, `m1-done`, `m2-done`, `m3-done`.
- M4-T0 expansion `47448e2`; M4-T1 is current HEAD.
- Next: M4-T2 — pure HTTP model types (`PreparedRequest`, `SendOptions`, `RawResponse`, `Timing`, `SendError`, cookie jar) in `restclient-http`.

## Last verification (actual results, 2026-11-28, M4-T1)
- `cargo check --workspace --all-targets` → clean.
- `cargo fmt --all -- --check` → clean.
- `cargo clippy --workspace --all-targets -- -D warnings` → clean.
- `cargo deny check` → `advisories ok, bans ok, licenses ok, sources ok` (ISC allowance added).
- `cargo audit` → pass (165 locked crates, no vulnerabilities).
- Note: new pins are not yet in `Cargo.lock` because no crate depends on them; dependency compile is verified in M4-T2 onward.

## Blockers
- None for local Rust checks. Nightly fuzz smoke cannot run locally (no rustup/nightly/cargo-fuzz/C++ compiler); CI covers it.

## Unverified
- WASM build (`wasm32-wasip2` target missing), Zed dev-extension install/UI behaviour, GitHub Actions execution.
- New dependency compile/runtime behaviour until M4 code uses them.

## Notes for next agent
- fmt/clippy: `/tmp/opencode/rust-tools/usr/bin`; cargo-deny: `/tmp/opencode/cargo-deny/cargo-deny-0.22.2-x86_64-unknown-linux-musl`; cargo-audit: `/tmp/opencode/cargo-audit/cargo-audit-x86_64-unknown-linux-musl-v0.23.0`.
- TLS provider: `rustls::crypto::ring::default_provider().install_default()` must run before any reqwest Client is built; ignore the "already installed" error.
- Language name must be exactly `HTTP (REST Client)` (D-004); repository URL is still a placeholder (OQ-006).
