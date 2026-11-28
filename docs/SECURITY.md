# SECURITY

Security requirements, threat model and reporting instructions.

> **Status:** These are the **non-negotiable requirements** from `prompt.md` §6, plus the design that implements them. Most controls arrive with milestones M3–M10; the M0 scaffold has no request execution yet. Nothing here should be read as a claim that the controls are already active.

---

## 1. Threat model

### Assets

- **Secrets:** tokens, passwords, API keys, cookies, client certificates supplied through `.http` files, `settings.json`, `.env`, or process environment variables.
- **Request/response history and response files:** may contain the above.
- **The user's workspace:** files, paths and internal network reachability.

### Adversaries and entry points

| Threat | Entry point | Mitigation |
|---|---|---|
| Secret leakage into logs, history or response files | `Authorization`, `Cookie`, `X-Api-Key` headers; sensitive variables | Mandatory redaction (§2) |
| Path traversal / symlink escape | `< ./file` file inclusion | Canonicalize and confine to workspace (§3) |
| Man-in-the-middle | HTTPS requests | TLS verification on by default (§4) |
| SSRF-like access to internal networks | Untrusted `.http` file opened and sent | `confirmHosts` allow-list, always show target host (§5) |
| Malicious response body | Server-controlled content | Never execute; detect binary; cap size; inject as plain text (§6) |
| Supply-chain compromise | Dependencies, GitHub Actions, release binaries | Audit/deny, SHA-pinned actions, checksums (§7) |

### Trust boundaries

```
Zed extension (WASM sandbox)  ──stdio/LSP──►  native LSP  ──library calls──►  core + HTTP crates
        ▲                                        ▲                              ▲
        │ user settings / runnables               │ workspace files              │ network
        └──────────────────────────────────────────┴──────────────────────────────┘
```

The WASM extension is sandboxed and contains no business logic. All file and network access happens in the native LSP/CLI. Logs flow to stderr only; stdout is reserved for the LSP protocol.

---

## 2. Redaction (non-negotiable)

Never write secrets to logs, request history, response files, crash output or diagnostics.

- Always redact these headers in every serialized form: `Authorization`, `Proxy-Authorization`, `Cookie`, `Set-Cookie`, `X-Api-Key`.
- Mark a variable sensitive when it comes from `$processEnv` or `$dotenv`, **or** when its name matches `(?i)(secret|token|password|key|authorization)`.
- Sensitive values are masked in hover, history and logs.
- Storing unredacted values in history requires `allowUnredactedHistory = true`; its default is off. With the default, persistent history contains no bodies, full URLs (only scheme/host) or raw header values (`SETTINGS.md` §3.2).

**User responsibility:** do not commit real secrets to `.http` files or `settings.json` in a shared repository. Prefer `$processEnv` / `$dotenv` with untracked `.env` files. Add `.env` to `.gitignore` (already done in this repository).

---

## 3. File inclusion safety

For `< ./file`, `<@ ./file` and `<@latin1 ./file`:

1. Resolve the path against the injected workspace root (callers pass the containing `.http` file's directory).
2. Canonicalize the path (resolving `..` and symlinks).
3. Reject paths that escape the canonicalized workspace root.
4. Reject every symlink component, even when the textual path stays inside the workspace.
5. Never treat included file contents as code — they are body bytes only.

The documented `allowExternalFiles` opt-in is not wired yet: the current preparer rejects all escapes. See `SETTINGS.md` §3.5.

---

## 4. TLS

- Certificate verification is **on by default** (`rejectUnauthorized = true`).
- Disabling verification is explicit, per host, through settings, and always produces a **visible warning diagnostic**. It is never a per-request directive that can be hidden in a file.
- Client certificates and extra CA bundles are configured through the `certificates` setting (P1).
- No OpenSSL dependency: the executor uses `rustls`, keeping behaviour consistent across platforms.

---

## 5. Host safety

- An untrusted `.http` file can point at internal or link-local addresses. Opening and sending it is analogous to SSRF.
- `confirmHosts` (P1) adds an allow-list prompt on first contact with a host.
- The response summary always shows the target host so the user can see where the request went.
- `timeoutMs`, `maxBodyBytes` and cancellation bound the impact of a hostile endpoint.

---

## 6. Response and history storage

- Response documents are written under `responseDir` (default `.restclient/responses`) as `.httpresp` files.
- The extension **never silently edits user files**. It only auto-adds `.restclient/` to `.gitignore` when the user explicitly opts in via a setting (`prompt.md` §4).
- On Unix, response files and history use user-only permissions (`0600` for files, `0700` for directories).
- Binary and image bodies are not dumped into text documents; they are saved to a file with a text summary.
- Only the last `maxResponses` (default 5) responses per request are retained; persistent history uses the same bound and is written atomically to `responseDir/history/history.jsonl`.
- `restclient.clearHistory` removes the in-memory records and the persistent history file, but intentionally leaves `.httpresp` documents for the user to review.
- `workspace/applyEdit` is never used to inject responses into the user's `.http` buffer unless explicitly opted in.

---

## 7. Supply chain and releases

- Dependencies are minimal, maintained and license-compatible; `deny.toml` allows only permissive licenses.
- CI runs `cargo audit` and `cargo deny check` (`audit.yml`), plus fmt/clippy/tests/MSRV/wasm/docs jobs (`ci.yml`).
- All GitHub Actions are pinned to commit SHAs (`DECISIONS.md#D-007`).
- Release artifacts use the naming contract `restclient-lsp-<version>-<target-triple>.{tar.gz|zip}` plus a `SHA256SUMS` file.
- The WASM extension verifies the `SHA256SUMS` checksum before making a downloaded binary executable (M7).
- No telemetry of any kind is collected (`prompt.md` §3.6).

---

## 8. Reporting a vulnerability

**Do not open a public issue for a suspected vulnerability.**

Report privately through the repository host's private vulnerability reporting flow: on GitHub, open the repository's **Security** tab and choose **Report a vulnerability** (GitHub Security Advisory). If that flow is unavailable, contact the maintainers privately through the repository's listed contact channel and request a private conversation.

Include:

- affected version or commit,
- reproduction steps (a minimal `.http` file if relevant),
- impact and any suggested mitigation,
- whether the issue is already public.

You should receive an acknowledgement; fixes are released with a CHANGELOG entry and a security note when the impact warrants it. A dedicated security email address has not been published yet — see `OPEN_QUESTIONS.md` OQ-007.

---

## 9. Review checklist (M10 hardening)

- [ ] No secret appears in any log, snapshot, history file or response document in integration tests.
- [ ] Path traversal and symlink escape tests pass for all three include forms.
- [ ] Unresolved variables are blocked by default; `warn` mode tested.
- [ ] TLS verification default tested; opt-out produces a visible diagnostic.
- [ ] Response/history file permissions checked on Unix.
- [ ] `cargo audit` and `cargo deny check` green in CI.
- [ ] Release checksums verified on a fresh machine for every supported target.
- [ ] This document and `README.md` known limitations are in sync with actual behaviour.
