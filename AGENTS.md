# AGENTS.md: Operating Manual for AI Coding Agents

Project: **REST Client for Zed** (Rust: WASM extension + LSP + CLI + core libs).
Full requirements and architecture: [`prompt.md`](./prompt.md). **This file defines HOW to work; `prompt.md` defines WHAT to build.**

This repo is worked on by multiple agents/models over time (different CLIs, different context limits, sessions that can die at any moment). Therefore:

> **The repository is the memory. Chat history is NOT.**
> Anything not written to a file and committed to git does not exist for the next agent.

---

## 0. TL;DR (read this if nothing else)

1. On session start, read in this order: `AGENTS.md` → `docs/STATE.md` → `docs/HANDOFF.md` → the current milestone in `docs/TASKS.md`. Only then touch code. Read `prompt.md` sections on demand, not in full, unless starting a new milestone.
2. Pick the **first unchecked task** in `docs/TASKS.md`. Do exactly one task at a time.
3. After **every task**: run the verify commands (section 5), tick the checkbox, update `docs/STATE.md`, commit. Never batch several tasks into one commit.
4. If you sense you are running low on context/tokens, or the user says so: **stop starting new work**, write `docs/HANDOFF.md` (template in section 8), commit, and tell the user.
5. Never invent APIs, crate versions, Zed behaviors, or file contents. Verify (section 6) or record as an open question.

---

## 1. File map: where state lives

| File | Purpose | Who updates | When |
|---|---|---|---|
| `AGENTS.md` | Rules (this file). Stable. | Human, or agent with user approval | Rarely |
| `prompt.md` | Product spec + architecture. Stable. | Human, or agent only to fix a verified error (log in DECISIONS) | Rarely |
| `docs/STATE.md` | **Single-glance status**: current milestone, current task, last green commit, blockers | Agent | After every task |
| `docs/TASKS.md` | Checklist of all milestones/tasks with acceptance criteria | Agent | After every task |
| `docs/HANDOFF.md` | Narrative note for the *next* agent: what I was doing, what's half-done, next 3 steps | Agent | End of every session (and when tokens run low) |
| `docs/DECISIONS.md` | ADR-style log: decision, alternatives, reason, date | Agent | Whenever a choice is made or a spec fact is verified/contradicted |
| `docs/OPEN_QUESTIONS.md` | Unresolved items needing human input or experiment | Agent | As they arise; strike through when resolved |
| `docs/ARCHITECTURE.md` | Living architecture (derived from prompt.md, kept accurate to the code) | Agent | When structure changes |
| `CHANGELOG.md` | User-facing changes | Agent | Per feature |

If any of the `docs/*` state files are missing, **creating them is task M0-T1** (templates in section 9).

Mirror files for other CLIs (create once in M0, as symlinks or one-line pointers; do not duplicate content):
`CLAUDE.md`, `GEMINI.md`, `.cursorrules`, `.github/copilot-instructions.md` → each says: *"Read AGENTS.md and follow it."*

---

## 2. Session protocol

### 2.1 Start of session (always, in this order)
```text
1. git status && git log --oneline -15          # is the tree clean? what happened recently?
2. cat docs/STATE.md docs/HANDOFF.md            # where are we?
3. sed -n '<current milestone block>' docs/TASKS.md
4. Run the verify suite (section 5) ONCE to confirm baseline is green.
   - If red: fixing the baseline is your first task. Log it in STATE.md under "Blockers".
5. State your plan for this session in <=5 lines (in chat), then begin.
```
If `git status` is dirty on arrival: the previous agent died mid-task. Read `HANDOFF.md`; if it doesn't explain the changes, inspect `git diff`, then **either finish and verify the task, or `git stash` it with a message and note it in HANDOFF.md**. Never silently discard or silently build on unexplained changes.

### 2.2 During a task (the loop)
```text
READ   → relevant prompt.md section + existing code it touches
PLAN   → 3-7 bullet plan; write it into docs/STATE.md "Current task plan"
TEST   → write/adjust tests first when behavior is specified (parser, resolver, executor)
CODE   → smallest change that satisfies the acceptance criteria
VERIFY → section 5 commands; all green
RECORD → tick TASKS.md, update STATE.md, add DECISIONS entry if any choice was made
COMMIT → one task = one commit (section 7)
```

### 2.3 End of session / low-token protocol
Trigger: you estimate <15% of your context remains, the user says they're running out of tokens, or a tool/CLI warns about limits.

1. **Stop** starting new tasks. Finish or cleanly park the current one (if it can't be finished in a few steps: `git stash` or commit to a `wip/<task-id>` branch with `WIP:` prefix and say so).
2. Make sure the tree compiles, or clearly mark in HANDOFF.md that it does not and why.
3. Write `docs/HANDOFF.md` (template, section 8). Update `STATE.md` and `TASKS.md`.
4. Commit: `chore(handoff): <task-id> <one-line status>`.
5. Tell the user: the commit hash, what's done, what's next, and the exact prompt to give the next model (section 10).

---

## 3. Task sizing & ordering rules

- A task must be completable in **one focused session segment (~30-90 minutes of work, one commit)**. If a task in `TASKS.md` is bigger, split it into sub-tasks (`M4-T3a`, `M4-T3b`) *before* starting and commit the split.
- Strict order: finish milestones in order (M0 → M10). Within a milestone, go top to bottom unless a task is marked `(parallel-ok)`.
- Do not start a milestone until the previous milestone's **acceptance gate** (in TASKS.md) is ticked with evidence (command output summary or commit hash).
- No scope creep. Ideas outside the current task go to `docs/OPEN_QUESTIONS.md` or a `Later` section of TASKS.md, not into the diff.
- Task IDs are permanent. Reference them in commits and docs.

---

## 4. Code & architecture rules (summary; details in `prompt.md`)

**Architecture invariants (do not violate without a DECISIONS entry + user approval):**
1. `restclient-syntax` and `restclient-core` are **pure**: no I/O, no async, no network, no filesystem, `#![forbid(unsafe_code)]`.
2. All HTTP goes through the `Transport` trait in `restclient-http`; everything above it is testable with a mock.
3. The WASM extension crate stays tiny. No heavy dependencies; no business logic. It only: registers language/LSP, locates/downloads the LSP binary.
4. The LSP must never write to **stdout** (reserved for the protocol). Logs → stderr via `tracing`.
5. The LSP never blocks its message loop on network I/O.
6. Secrets never reach logs, history, snapshots, or response files unredacted.
7. The hand-written Rust parser is the semantic source of truth; the tree-sitter grammar is for editor highlighting only.
8. LSP positions are **UTF-16 code units**; internal spans are **byte offsets**. Always convert through the shared helper; never hand-roll.

**Style/quality gates:**
- No `unwrap()`/`expect()`/`panic!`/`todo!` in non-test code. Use `thiserror` errors in libs, `anyhow` only in binary `main`.
- Public items documented. Public enums that may grow: `#[non_exhaustive]`.
- No new dependency without: (a) checking it's maintained, (b) license in `deny.toml` allow-list, (c) a one-line justification in DECISIONS.md. Prefer std/existing deps.
- Every behavior change ships with a test. Parser/resolver changes need snapshot (`insta`) and/or property tests.
- Do not leave commented-out code, stray `println!`/`dbg!`, or TODOs without a task ID (`// TODO(M5-T4): ...`).
- Write complete files. Never leave placeholders like `// rest of code...`.

---

## 5. Verification commands (the definition of "green")

Run from repo root. A task is **not done** until all applicable commands pass.

```bash
# Fast loop (run constantly)
cargo check --workspace --all-targets

# Required before every commit
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Required when touching the WASM extension (src/lib.rs, extension.toml)
cargo build --release --target wasm32-wasip2       # extension crate only
# plus: manual dev-extension install check noted in HANDOFF.md if you can't run Zed

# Required when touching dependencies
cargo deny check && cargo audit

# Required when touching parser/interpolation (M2, M3)
cargo +nightly fuzz run <target> -- -max_total_time=60   # smoke run

# Required at milestone gates
cargo doc --workspace --no-deps                     # no warnings
cargo test --workspace --doc
```

Rules:
- Paste (or summarize) the **actual** result in STATE.md under "Last verification". Do not claim green without running.
- If you cannot run something (no Zed installed, no network, no nightly), say so explicitly in STATE.md and HANDOFF.md under "Unverified". Never imply it was verified.
- Don't "fix" a failing test by weakening it. If a test is wrong, explain why in the commit body.
- Flaky test = bug. Fix or quarantine with a tracked task; never retry-until-green.

---

## 6. Accuracy rules (anti-hallucination protocol)

1. **Zed API facts**, crate APIs and versions: verify against current docs (`zed.dev/docs/extensions/*`, `docs.rs/<crate>/<version>`) or the crate source in `~/.cargo/registry` **before** writing code that depends on them. Use `cargo doc --open`/`cargo tree`/reading source rather than memory.
2. If you can't verify: write a **spike** (tiny throwaway test/example) to learn the real behavior, then record the result in `DECISIONS.md` (`Verified:` / `Contradicted:` prefix).
3. Facts are tagged in DECISIONS.md with a date. If something is older than the current Zed release you're targeting, re-verify.
4. Copy exact error messages when debugging; don't paraphrase them into guesses. Debug by reproducing, then bisecting, not by speculative rewrites.
5. When the spec (`prompt.md`) conflicts with reality: reality wins. Update the design, log it in DECISIONS.md, add to the README "Known limitations" if user-visible, and tell the user. Do not silently diverge.
6. Prefer reading the existing code over assuming its shape. Before editing a file, open it. Before adding a function, search for an existing one (`rg`).
7. Never fabricate test fixtures from memory of another tool's output; derive them from the spec, or capture real output.
8. When unsure whether to proceed: ask in `OPEN_QUESTIONS.md`, choose the **reversible** option, continue with other tasks.

---

## 7. Git & commit conventions

- Branching: work on `main` for early milestones if solo; otherwise `feat/<task-id>-<slug>`. Park unfinished work on `wip/<task-id>`.
- **Commit after every task** (and at least every ~45 minutes of work). Small, atomic, compiling commits.
- Format (Conventional Commits + task id):
  ```text
  feat(syntax): parse multipart bodies [M2-T5]

  - what changed and why (1-3 bullets)
  - Verified: fmt, clippy, test (workspace) green
  - Refs: docs/DECISIONS.md#D-014
  ```
  Types: `feat fix refactor test docs chore perf ci build`. Scope = crate name or `ext`, `ci`, `docs`.
- Never commit: secrets, `.env`, build artifacts (`target/`), response dumps, IDE files. Keep `.gitignore` correct.
- Never rewrite published history (`push --force`) without user approval.
- Never leave the working tree in a state that fails `cargo check` on a commit to `main`, unless the commit message starts with `WIP:` and HANDOFF.md says so.

---

## 8. HANDOFF.md template (overwrite each time)

```markdown
# HANDOFF
Updated: <ISO datetime>  |  By: <model/CLI name>  |  Commit: <short hash>

## Where we are
Milestone: M<n> - <name>   Task: M<n>-T<m> - <title>   Status: <not-started|in-progress|blocked|done>

## What I just did (facts only)
- <bullet, with file paths>

## Half-finished / uncommitted
- <exact files + what remains; or "none, tree clean">

## Next 3 steps (concrete, in order)
1. <command or file to open + what to do>
2. ...
3. ...

## Gotchas learned this session
- <non-obvious things that cost time; error messages + fixes>

## Unverified / assumptions
- <things I assumed or couldn't run>

## Open questions for the human
- <list, also mirrored in OPEN_QUESTIONS.md>

## State of the build
cargo check: <pass/fail>  clippy: <pass/fail>  tests: <N passed/M failed>  wasm build: <pass/fail/not run>
```

---

## 9. Templates for state files (create in M0-T1)

### `docs/STATE.md`
```markdown
# STATE (keep under 60 lines; overwrite fields, don't append history)
Last updated: <ISO datetime> by <agent>
Current milestone: M0
Current task: M0-T1
Last green commit: <hash or none>
Baseline: <green|red>  (cargo check/clippy/test)

## Current task plan
- <bullets>

## Last verification
<command → result summary>

## Blockers
- none

## Unverified
- none
```

### `docs/TASKS.md`
Seed with the milestone table from `prompt.md` §11, expanded into tasks like below. **Keep checkboxes accurate; they are the source of truth for progress.**

```markdown
# TASKS
Legend: [ ] todo  [~] in progress  [x] done  [!] blocked   (parallel-ok) = independent

## M0 - Scaffold & verified facts
Gate: CI green; all crates compile; wasm target builds; DECISIONS.md has verified answers to prompt.md §13
- [ ] M0-T1 Create docs/{STATE,TASKS,HANDOFF,DECISIONS,OPEN_QUESTIONS,ARCHITECTURE}.md + CLAUDE.md/GEMINI.md pointers
- [ ] M0-T2 Cargo workspace, rust-toolchain.toml (stable + wasm32-wasip2), shared [workspace.lints], rustfmt/clippy config
- [ ] M0-T3 Empty crates: restclient-{syntax,core,http,lsp,cli} compile (lib.rs/main.rs stubs with docs)
- [ ] M0-T4 extension.toml + src/lib.rs stub implementing zed::Extension; builds for wasm32-wasip2
- [ ] M0-T5 deny.toml, LICENSE-MIT, LICENSE-APACHE, README skeleton, .gitignore
- [ ] M0-T6 CI skeleton (fmt, clippy, test matrix, wasm build)
- [ ] M0-T7 Spikes + verification of prompt.md §13 questions (1-6); record results in DECISIONS.md
- [ ] M0-GATE Confirm gate, tick with evidence

## M1 - Language support (grammar + queries + snippets)
Gate: dev extension shows highlighting, outline, and a runnable ▶ per request
- [ ] M1-T1 Choose & pin tree-sitter HTTP grammar rev in extension.toml (DECISIONS entry)
- [ ] M1-T2 languages/http/config.toml + highlights.scm
- [ ] M1-T3 outline.scm (requests, @name)
- [ ] M1-T4 runnables.scm emitting tag `http-request`; document tasks.json
- [ ] M1-T5 injections.scm (JSON/XML/GraphQL by Content-Type)
- [ ] M1-T6 brackets/indents/folds + snippets/http.json
- [ ] M1-T7 languages/http-response (config + highlights + injections)
- [ ] M1-GATE

## M2 - Parser (restclient-syntax)
Gate: all P0 syntax parsed; proptest + fuzz smoke clean; snapshot corpus committed
- [ ] M2-T1 Span, Position (byte↔UTF-16) utilities + tests (emoji, CRLF)
- [ ] M2-T2 AST types (prompt.md §5.1)
- [ ] M2-T3 Block splitter on `###` + comment/directive lexing
- [ ] M2-T4 Request line + multi-line URL continuation
- [ ] M2-T5 Headers + body (raw, form, file include, multipart)
- [ ] M2-T6 File variables + Template parsing `{{var}}`, escaping
- [ ] M2-T7 Diagnostics for syntax errors (never panic)
- [ ] M2-T8 insta snapshots for fixtures; proptest invariants; cargo-fuzz target
- [ ] M2-T9 criterion benchmark (10k lines)
- [ ] M2-GATE

## M3 ... M10
(Expand each from prompt.md §11 into tasks with the same granularity BEFORE starting that milestone. Commit the expansion as `docs(tasks): expand M<n>`.)
```

### `docs/DECISIONS.md`
```markdown
# DECISIONS (append-only)
## D-001 <title>   (YYYY-MM-DD, by <agent>)
Context: ...
Decision: ...
Alternatives: ...
Consequences: ...
Status: accepted | superseded by D-0xx
```
Prefix verified external facts: `Verified (2026-..): window/showDocument is honored by Zed vX.Y: <evidence>`.

---

## 10. Switching models / CLIs: the resume prompt

Give the new agent exactly this (fill in nothing else):

```text
You are continuing an in-progress Rust project. Read AGENTS.md first and follow it exactly.
Then read docs/STATE.md and docs/HANDOFF.md, run the baseline checks from AGENTS.md section 5,
and continue with the first unchecked task in docs/TASKS.md. Do not rely on any prior chat.
Commit after every task. If you run low on context, follow AGENTS.md section 2.3.
```

Model-agnostic guidelines (so weaker/smaller-context models still succeed):
- Keep files small (<400 lines where practical) and modules cohesive; this reduces what any agent must load.
- Don't dump whole files into context needlessly: use `rg`, `sed -n 'a,bp'`, `cargo doc`, `cargo tree`.
- Prefer explicit, boring code and descriptive names over cleverness; leave "why" comments on non-obvious logic and link the DECISIONS id.
- Put cross-crate contracts in doc comments at the trait/type definition (e.g., `Transport`, `ResponsePresenter`, asset naming contract) so they're discoverable locally.
- Large outputs (test logs, fuzz output) → redirect to a file under `target/agent-logs/` and read the tail. Don't paste megabytes into chat.

---

## 11. Performance & efficiency guidelines for the *agent*

- Use `cargo check` in the inner loop (much faster than `build`/`test`); run full tests at task end.
- Use `cargo test -p <crate> <filter>` while iterating; run the workspace suite before commit.
- Use `cargo nextest` if installed. Use `sccache`/`mold` if available (never required).
- Batch independent file reads/searches in one step; avoid re-reading unchanged files.
- Don't rewrite a file to change 3 lines; use targeted edits.
- Stop and re-plan after **3 failed attempts** at the same error: write down what was tried in STATE.md "Blockers", revisit assumptions (section 6), or mark the task `[!]` and move on to the next independent task / ask the human.

**Runtime performance budgets (enforced by benchmarks from M2 on; regressions >20% require a DECISIONS entry):**
- Parse 1,000-line file: < 1 ms. Full 10k-line: < 15 ms.
- Completion p95 < 20 ms on a 5k-line file; diagnostics debounce ≈150 ms and never block typing.
- LSP idle memory < 50 MB; no unbounded caches (responses, history, cookies capped and configurable).
- WASM extension binary stays small (target < 1 MB); no heavy deps.

---

## 12. Definition of Done: per task

- [ ] Acceptance criteria in TASKS.md are met (re-read them literally).
- [ ] Tests added/updated and passing; no weakened assertions.
- [ ] fmt + clippy (`-D warnings`) + tests green; extra checks from section 5 where applicable.
- [ ] Docs updated if behavior/config/architecture changed (SETTINGS.md, SYNTAX.md, ARCHITECTURE.md, README).
- [ ] No secrets, debug prints, dead code, or untracked TODOs.
- [ ] TASKS.md ticked, STATE.md updated, DECISIONS.md updated if a choice was made.
- [ ] Committed with task id.

## 13. Definition of Done: per milestone gate
- [ ] All tasks ticked; gate criteria demonstrated (command output/commit hash recorded in TASKS.md next to the gate).
- [ ] Full verification suite green on a clean checkout (`git stash -u` or fresh clone sanity check).
- [ ] CHANGELOG.md updated; ARCHITECTURE.md matches reality.
- [ ] HANDOFF.md refreshed. Tag `m<n>-done`.

---

## 14. Escalation: when to stop and ask the human

Stop and write to `OPEN_QUESTIONS.md` (then tell the user) before:
- Changing the three-tier architecture or any invariant in section 4.
- Adding a dependency with a non-permissive license, or any network call other than user-initiated requests and release downloads.
- Touching user files outside the configured response directory.
- Publishing (extensions registry PR, crates.io, GitHub release, tags beyond local milestone tags).
- A spec/platform conflict that removes a P0 feature.
- Anything destructive: deleting history, force-push, mass file removal.

Everything else: make the reversible choice, log it, keep moving.

---

## 15. Quick reference: crate responsibilities

| Crate | Does | Must NOT |
|---|---|---|
| `restclient-syntax` | Lex/parse `.http` → AST + diagnostics + spans | Do I/O, resolve variables, know about HTTP clients |
| `restclient-core` | Variables, environments, request model, response store, redaction | Do I/O, async, networking |
| `restclient-http` | `Transport` impls, auth, cookies, TLS, proxy, timing | Know about LSP or UI |
| `restclient-lsp` | LSP protocol, commands, presenters, settings, file watching | Block the loop; write to stdout; embed parsing logic |
| `restclient-cli` | Terminal UX over core+http | Duplicate logic that belongs in core |
| root WASM ext | Language registration, LSP binary lookup/download | Contain business logic or heavy deps |
