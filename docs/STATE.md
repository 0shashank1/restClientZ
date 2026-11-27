# STATE (keep under 60 lines; overwrite fields, don't append history)
Last updated: 2026-11-28T03:35:00Z by OpenCode Agent
Current milestone: M3 - Core variables/environments (M0/M1/M2 tags `m*-done`; DOC-1 complete)
Current task: M3-T5c - XPath extraction for XML bodies (next; not started)
Last green commit: 0d9e7cc (M3-T5a); M3-T5b changes verified and committed in this task
Baseline: green for all locally runnable checks; wasm + Zed UI + nightly fuzz smoke unverified locally

## Current task plan
- M0-T1 … M0-T7 and M0-GATE: done, committed individually (see git log).
- DOC-1: complete user documentation (SYNTAX, SETTINGS, SECURITY, QA, README). [done]
- M1-T1: pin tree-sitter HTTP grammar in extension.toml. [done]
- M1-T2: create languages/http/config.toml + highlights.scm. [done]
- M1-T3: outline.scm anchored on `###` comment nodes plus `@name` captures (D-017). [done]
- M1-T4: runnables.scm with tag `http-request`; document tasks.json override (D-015/D-019). [done]
- M1-T5: injections.scm for JSON/XML/GraphQL bodies based on Content-Type (D-020/D-021). [done]
- M1-T6: brackets/indents + snippets (D-022/D-023); no folds.scm (unsupported by Zed). [done]
- M1-T7: http-response language via second pinned grammar `http_message` (D-024). [done, commit ee3e657]
- M1-T7b: compare tree-sitter and Rust request boundaries over fixtures. [done, commit 61977e6; moved to M2 by D-025]
- M1-GATE: closed with query-level evidence; UI verification still pending a Zed install. [done]
- M2-T1: byte↔UTF-16 `Span`/`Position`/`LineIndex` with emoji/CRLF tests (D-026). [done, commit 2da798f]
- M2-T2: AST types with spans and documented representation details (D-027). [done, commit 18079ee]
- M2-T3: line lexer + `split_blocks` on `###`, names/titles/directives (D-028). [done, commit c52f4b7]
- M2-T4: request line, methods (incl. custom), version and URL continuations (D-029). [done, commit dbb50fc]
- M2-T5: headers and body forms (raw/form/file include/multipart) (D-030). [done, commit 239e7c6]
- M2-T6: file variables, `\{{` escaping and `parse_document` (D-031). [done, commit a9c958f]
- M2-T7: byte-span syntax diagnostics, `ParseResult` and no-panic smoke test (D-032). [done, commit 186cd1e]
- M1-T7b: tree-sitter/Rust `###` boundary agreement over fixtures, golden rows + regression test (D-033). [done, commit 61977e6]
- M2-T8 split into M2-T8a snapshots, M2-T8b proptest, M2-T8c cargo-fuzz (AGENTS.md §3).
- M2-T8a: insta snapshots for fixture ASTs/diagnostics and diagnostic order clarification (D-034/D-035). [done, commit a334b2b]
- M2-T8b: proptest invariants for no panic and in-bounds UTF-8 spans (D-036). [done, commit 8c9e849]
- M2-T8c: independent fuzz workspace + `parse_document` target, NCSA allow entry (D-037). [done locally, uncommitted; nightly smoke only in CI]
- M2-T9: criterion `parse_bench` for 1k/10k lines; 434 µs / 4.38 ms baseline (D-038). [done, uncommitted]
- M2-GATE: closed with clean-clone verification, docs refresh and local tag `m2-done`; fuzz smoke CI-only. [done]
- M3 expanded into M3-T1…T7 + M3-GATE from `prompt.md` §3.2/§5.2/§2; commit `docs(tasks): expand M3`. [done]
- M3-T1: `ResolvedValue`, `Sensitivity`, `mask`, `redact_header_value`, `ResolveError` (D-039). [done, commit f44eb80]
- M3-T2: `Environment`, `merge_layers` (first-wins), `EnvironmentSet` active/`$shared` lookup (D-040). [done, commit d1ef4de]
- M3-T3: on-demand `Resolver`, cycle chains and 64-level limit (D-041). [done, commit ceb1968]
- M3-T4: `SystemProvider` and pure `resolve_system` for seven P0 system variables (D-042). [done, commit bd761dd]
- M3-T5 split into T5a/T5b/T5c (store, JSONPath, XPath); docs-only commit. [done]
- M3-T5a: immutable snapshots and bounded FIFO `ResponseStore` (D-043). [done, commit 0d9e7cc]
- M3-T5b: request-variable parser, status/header/body paths, whole-body `*` and pinned `serde_json_path` (D-044). [done, uncommitted]
- M3-T5c: XPath extraction for XML bodies. [next]

## Last verification (actual results, 2026-11-28)
- `cargo check --workspace --all-targets` → clean.
- `cargo fmt --all -- --check` → clean (rustfmt 1.11.0, extracted from local RPM).
- `cargo clippy --workspace --all-targets -- -D warnings` → clean (clippy 0.1.100).
- `cargo test --workspace` → 0 failed across all targets (44 core + 64 syntax + 3 snapshot + 2 proptest + 1 boundary tests); `cargo test --workspace --doc` → 0 failed.
- `cargo doc --workspace --no-deps` → clean (benign cdylib doc-test warning).
- `cargo deny check` → `advisories ok, bans ok, licenses ok, sources ok`; 2 duplicate-version warnings.
- `cargo audit` → pass: 1571 advisories loaded, 160 locked crates scanned, exit 0.
- M3-T4/T5a/T5b full suite: check, fmt, clippy `-D warnings`, workspace tests (44 core + 64 syntax + 3 snapshot + 2 proptest + 1 boundary), doc-tests, `cargo doc`, both `deny check` invocations and `audit` all green.
- `cargo build --release --target wasm32-wasip2 -p restclient-ext` → FAILED locally: E0463, target not installed (D-006); CI job added.
- Markdown link check: all `docs/*.md` and `README.md` relative links resolve to existing files.
- `tree-sitter query` (v0.25.10, pinned grammar): highlights 38, outline 10, runnables 10, injections 12, indents 10 captures; brackets 6 on variables fixture; all exited 0 (D-021/D-023).
- `extension.toml` + both language configs parse as TOML; snippet file parses as JSON with 7 entries.
- `http_message` grammar (D-024): highlights/injections exit 0 on both response fixtures; 12/2 captures on `response.httpresp`, 6/2 on `response-sniffed.httpresp`.
- `cargo test -p restclient-syntax` → 64 unit, 3 snapshot, 2 proptest and 1 boundary tests pass; no `.snap.new`; clippy `-D warnings` clean.
- `cargo test -p restclient-core` → 44 unit tests pass (M3-T1/T2/T3/T4/T5a/T5b); clippy `-D warnings` clean.
- `cargo check --manifest-path fuzz/Cargo.toml` → clean when `link_libfuzzer` is temporarily disabled (no C++ compiler locally); `cargo deny --manifest-path fuzz/Cargo.toml check` → all four checks ok.
- `cargo bench -p restclient-syntax --bench parse_bench` (10 samples, 1 s) → 1k lines 434 µs, 10k lines 4.38 ms; both within budget (D-038).
- Fresh clean clone of `989f900`: `cargo check --workspace --all-targets` clean; `cargo test --workspace` 0 failed (64 unit + 3 snapshot + 2 proptest + 1 boundary).

## Blockers
- None for local Rust checks.

## Unverified
- WASM build, Zed dev-extension install/UI behaviour, GitHub Actions execution.
- 60-second nightly fuzz smoke: no `rustup`/nightly/`cargo-fuzz`/C++ compiler locally (M2-T8c; CI job will run it); GitHub Actions execution.
- Documented settings/features are specified but not implemented until their milestones (marked in each doc).

## Notes for next agent
- fmt/clippy binaries: `/tmp/opencode/rust-tools/usr/bin` (prepend to PATH).
- cargo-deny: `/tmp/opencode/cargo-deny/cargo-deny-0.22.2-x86_64-unknown-linux-musl/cargo-deny`.
- cargo-audit: `/tmp/opencode/cargo-audit/cargo-audit-x86_64-unknown-linux-musl-v0.23.0/cargo-audit`.
- M1 language name must be exactly `HTTP (REST Client)` (D-004); do not use plain `HTTP`.
- Replace placeholder repository URL before publishing (OQ-006); security contact TBD (OQ-007).
- Verified Zed task/keymap syntax is recorded in D-015; reuse it rather than re-deriving.
