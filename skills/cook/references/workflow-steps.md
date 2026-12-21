# Unified Workflow Steps

## Contents

- [Step 0: Setup](#step-0-setup)
- [Step 1: Design (skip if plan path provided)](#step-1-design-skip-if-plan-path-provided)
- [Step 2: Planning (orchestrator-run — skip if plan path provided)](#step-2-planning-orchestrator-run--skip-if-plan-path-provided)
- [Step 3: Implementation (sub-agent per phase — MANDATORY)](#step-3-implementation-sub-agent-per-phase--mandatory)
- [Step 4: Testing](#step-4-testing)
- [Step 5: Combined Review — sized by the diff (MANDATORY)](#step-5-combined-review--sized-by-the-diff-mandatory)
- [Step 6: Finalize](#step-6-finalize)
- [Workflow Summary](#workflow-summary)
- [Critical Rules](#critical-rules)

Single workflow. Step 1 (Design) is run by the orchestrator; every implementation phase is dispatched to a sub-agent — the orchestrator never edits production code in-line during Step 3.

**ALWAYS create a task list.** A task list MUST always be created for every run — no exceptions. Use `TaskCreate` up front and keep it updated via `TaskUpdate` throughout.

**Task Tool Fallback:** `TaskCreate`/`TaskUpdate`/`TaskGet`/`TaskList` are CLI-only — unavailable in VSCode extension. If they error, still create the task list via `TodoWrite`. The task list is never skipped; only the tool used to hold it changes.

## Step 0: Setup

1. Parse input.
2. If input is a path to `plan.md` or `phase-*.md`, set active plan and skip Steps 1–2.
3. Otherwise continue from Step 1 (Design) — see `design-phase.md`.
4. **ALWAYS** use `TaskCreate` to seed workflow step tasks (with dependencies if complex). This is mandatory — a task list must exist before proceeding. Fall back to `TodoWrite` only if Task tools error.

**Output:** `✓ Step 0: Setup complete - [plan-loaded | full-workflow]`

## Step 1: Design (skip if plan path provided)

Full detail in **`design-phase.md`** (it runs `~/.claude/skills/brainstorm-pro/references/design-flow.md`) — this is the `brainstorm-pro` flow run in-line, through its
design stage only. Summary:

| Sub-step | What happens | Delegation |
|---|---|---|
| 1A Deep Scout | CLAUDE.md + rules, related dirs/features, cross-repo, docs, user memory. Produce reuse opportunities / conflict risks / open questions. | Orchestrator synthesizes; code reading runs in `explore` (Sonnet; fallback `general-purpose`, Sonnet) per `design-flow.md` Phase 1 (conclusions with citations, not file dumps) |
| 1B Best-Practice Research | Conditional — only if no in-repo precedent AND well-trodden externally AND a real design fork. Orienting pass by default. | Orchestrator; `document-specialist` / context7 / WebSearch optional |
| 1C Q&A Loop | ONE round at a time (one question, or up to 4 independent ones) on a local HTML question page (`../brainstorm-pro/references/html-interview.md`): full card, multi-choice + recommendation, answers sent back from the page (or pasted), mini re-explore between rounds, ≥1 brutal-honesty pushback, a playback card (Vietnamese: "Thẻ phát lại", no recommendation) before the approaches. **Cap 8 rounds.** | Orchestrator only |
| 1D Approaches | 2-3 approaches with pros/cons/effort, recommendation first — the last question on the interview page. | Orchestrator only |
| 1E Design review | The design written to `<plan-dir>/design.md` (brainstorm-pro's spec structure), self-reviewed + builder check, shown on a review page (`--serve`) — **notes per section, then Approve (Duyệt)**. | Orchestrator; builder check agent (`../brainstorm-pro/references/builder-check.md`) |

**This step is interactive.** The "no approval stops" rule does NOT apply here — it starts at Step 2.

**Terminal difference vs `brainstorm-pro`:** no `spec.md` is written and the `ck-plan` skill is NOT invoked.
The approved `<plan-dir>/design.md` is the design; Step 2 writes the plan next to it.

**Output:** `✓ Step 1: Design approved - scout [N] actions, Q&A [M] rounds, [K] sections, [J] acceptance criteria`

## Step 2: Planning (orchestrator-run — skip if plan path provided)

<HARD-GATE>
The orchestrator writes the plan ITSELF using Write. Do NOT dispatch a `planner` (or any other)
sub-agent for this step. The orchestrator just held the design conversation — it has the scout
findings, the Q&A answers, and the design review's notes in context. A sub-agent has none of that
and would re-derive (and distort) requirements the user already settled. Sub-agent delegation begins
at Step 3.
</HARD-GATE>

### Format: reuse `ck-plan`'s (do NOT invent one)

Cook does not delegate planning, but it does not define its own plan format either. **Load these
three files BEFORE writing anything** and follow them:

- `../ck-plan/references/plan-writing.md` — plan.md and phase-file templates, phase sizing, step
  rules, self-review
- `../ck-plan/references/plan-organization.md` — plan dir naming + layout, file creation order and the
  Phases table, status-update rules
- `../ck-plan/references/output-standards.md` — frontmatter schema + auto-population rules, tag
  vocabulary, writing style

Concretely that means:

- **Plan dir:** resolve it per ck-plan's SKILL.md § "Plan Directory Resolution" — an explicit path
  in the arguments wins, otherwise `{plan-root}/{YYYY-MM-DD}-{kebab-slug}/` where `{plan-root}` is
  the project's existing plan directory (`plans/`, else `ai_docs/`, else `docs/plans/`). Never in
  the user's home directory — always the current project.
- **Write the files yourself** with `Write`. There is no scaffolding CLI. The orchestrator owns the
  `## Phases` table end to end: one row per `phase-XX-*.md`, same order, human-readable link text,
  `Status` starting at `Pending`. Adding a phase = write the file, insert the row.
- **`plan.md` and phase files:** `plan-writing.md` § plan.md and § Phase file; frontmatter per `output-standards.md` (`branch` = `git branch --show-current`).
- **Writing style:** ck-plan's — bullets, short complete sentences, every block readable on its own.

**Where cook's own artifacts live in that format:**

| Cook concept | Goes into |
|---|---|
| Approved design (`design.md`, already in the plan dir) | `plan.md` links it right after `## Overview` (`Design: [design.md](./design.md)`) — never copy it in |
| Acceptance criteria (`design.md` § Done criteria (Tiêu chí hoàn thành), verbatim) | `plan.md` `## Acceptance Criteria` — Step 5 Section A verifies against it, so it is the authoritative contract |
| Per-phase "Done when" | that phase file's **Success Criteria** section |
| Per-phase file ownership | that phase file's **Related Code Files** section — must be disjoint across phases marked parallel |
| AC traceability (design.md § AC traceability (Truy vết AC), when 1A saved stories) | plan.md `## AC Traceability`: AC, Text and Status copied verbatim, Where = the owning phase file; that phase's **Success Criteria** lists its row ids |
| Open Items | `plan.md` `## Open Items` |

Scope/file-ownership/Success-Criteria blocks are passed **verbatim** into each Step 3 sub-agent
prompt, so write them to be read by an agent with no other context.

**ck-plan rules that do NOT carry over:**

- No `AskUserQuestion` for unresolved questions after the plan is written — cook never stops for the
  user from Step 2 onward (exceptions: `../SKILL.md` § Gates). Genuinely deferred decisions go to `## Open Items`.
- No "create plans only, do not implement" — cook continues into Step 3 in the same run.
- No research / red-team / validate subcommands, and no separate task hydration here
  (Step 3 owns the task list).
- Still no `spec.md`, no `ck-plan` invocation, no `planner` sub-agent.

### Other Step 2 rules

- Size phases per `../ck-plan/references/plan-writing.md` § Sizing phases.
- Plans are local working artifacts — write them, never commit them.

**Plan self-review (orchestrator, no user gate):** run `../ck-plan/references/plan-writing.md` § Self-Review, plus one cook-only check: `plan.md` has `## Acceptance Criteria` matching design.md § Done criteria. Fix issues inline (plan files only — never production code). Report its result in the Output line below, not as a separate line.

**Output:** `✓ Step 2: Plan created - [N] phases - ck-plan format - self-review [clean | K fixes]`

Report the plan overview with its phases and continue straight to implementation — do not stop for approval.

## Step 3: Implementation (sub-agent per phase — MANDATORY)

**Task hydration:**
1. `TaskList` first — phase tasks exist only if cook already ran on this plan in this session (ck-plan creates none).
2. If phase tasks exist → pick them up, skip re-creation.
3. If no tasks → **ALWAYS** `TaskCreate` one task per phase file that still has an unchecked `[ ]` box, or has no box at all while its Phases-table Status is not `Complete` (not one per box), with priority order and metadata (`phase`, `planDir`, `phaseFile`). Never proceed to dispatch without a task list.
4. Tasks can be blocked by other tasks via `addBlockedBy`.

Cook commits on the current branch, except in two cases: the current branch is the repo's default branch (`git symbolic-ref --short refs/remotes/origin/HEAD` without `origin/`; no remote HEAD → `main` or `master`) in the main checkout (`git rev-parse --git-dir` equals `--git-common-dir`) and the repo's CLAUDE.md does not say to commit straight on it, or the user's rules forbid committing on the current branch (e.g. `master`). Then first create a new branch (the one their rules name) in its own worktree, as the `Git worktrees` rule in `~/.claude/CLAUDE.md` says (never `git switch -c` in the current checkout), and record the branch and worktree path in `## Claude's calls`. Rules with no name pattern → `<ticket>-<slug>` (`<slug>` = the plan dir name without its date and ticket; no ticket → `<slug>` alone). A name that exists locally or on the remote → add `-2` (then `-3`, …). Cook never switches to an existing branch. From then on that worktree is the repo's working directory: record the Step 3 start commit and status there, give its absolute path in every sub-agent prompt as the directory to work in (any plan path into the main checkout means the same relative path under the worktree), and run Steps 4–6's git and test commands there. When the rule adds the `.worktrees/` line to `.gitignore`, that commit lands before the start record, so it is not a file with changes from before the run. The plan stays in the main checkout's plan root; update the plan frontmatter `branch` to the new branch. For a branch created through the worktree rule, `<base-branch>` in Steps 5–6 means the remote ref it was cut from (`origin/<the branch the user names, else the default branch>`), not a possibly stale local branch.

Before dispatching phase 1, for every repo the plan touches, record and write down literally (shell variables do not survive between calls): `git rev-parse HEAD` (the Step 3 start commit — Step 5's size check needs it when the work is committed on the base branch itself), `git status --porcelain --untracked-files=all` (the files with changes from before this run), and `git hash-object <file>` for each of those files that exists as a regular file (record a deleted one as `deleted`).

**Dispatch rules:**
- **One sub-agent per phase.** Read the `phase-XX-*.md` file, extract scope/files/acceptance criteria, embed verbatim into the sub-agent prompt; paste plan.md's Global Constraints first (§ Report contract, **Global Constraints** paragraph).
- **Every-prompt lines.** Append the two lines from `subagent-patterns.md` § Every prompt (Batch independent reads, Subagent boundary) to every sub-agent prompt cook writes. End every Step 3 prompt with the § Report contract block, verbatim, then those two lines.
- **MANDATORY `TaskUpdate` `in_progress` BEFORE every dispatch.** Mark the phase task `in_progress` immediately before spawning its sub-agent — never dispatch a phase whose task is still `pending`.
- **Parallel when independent.** Phases with disjoint file ownership are dispatched in a single message with multiple `Agent` tool calls.
- **Sequential when dependent.** Wait for prerequisite phase to return before dispatching the next.
- **File ownership boundaries** MUST be in the prompt to prevent concurrent collisions.
- **Frontend phases** → `designer` subagent. **Backend / general phases** → `executor`. Verify both names against the session's agent registry first (see `subagent-patterns.md` § Agent Name Mapping).
- **MANDATORY `TaskUpdate` `complete` once a phase is done.** As soon as a phase's report passes § Report check, status and commit and its commit lands (or nothing is left to commit, § Report check, status and commit), `TaskUpdate` that task to `complete` — in the SAME turn, before dispatching or reporting anything else. Do NOT batch these updates to the end of the workflow.

<HARD-GATE>
The task list MUST be kept in lock-step with reality after EVERY phase: `in_progress` before dispatch, `complete` once its report passed the check and its commit landed (or nothing was left to commit, § Report check, status and commit). A phase awaiting an answer, a re-dispatch or a split stays `in_progress` (once split, the original task is deleted, the **Status handling** list in § Report check, status and commit) and does not block dispatching phases that do not depend on it. If you are about to move to Step 4 and any phase's task is not `complete`, STOP and settle it first. A phase is not "done" until its task status reflects it.
</HARD-GATE>

**Forbidden:** orchestrator using Edit/Write on production files during Step 3. If a sub-agent fails or returns incomplete work, dispatch another sub-agent (`debugger` / `executor`) — do not patch in-line. Commits, the Step 6 squash (`scripts/squash.mjs`: it moves the branch ref and leaves every file as it is) and the Step 6 push are bookkeeping, not edits. The orchestrator never runs a git command that changes file content (`revert`, `checkout`, `reset`, `stash`); the one exception is in Step 6: the fetch + merge (and `git merge --abort` on a conflict) the user's push rules require before a push.

### Report contract

Paste this block verbatim at the end of every Step 3 prompt, every fix prompt in Steps 4 and 5 (including the revert agent), and the Step 6 `writer` prompt. Templates below refer to it as `<Report contract block, verbatim>`.

**Global Constraints.** Paste plan.md's `## Global Constraints` section verbatim at the top of every
Step 3 prompt, every fix prompt in Steps 4 and 5, and the revert agent's prompt, under the heading
`## Global Constraints (apply to every change you make)`, then the phase file content (or the fix
brief). A plan without the section (older plans) gets nothing pasted.

For a fix batch, revert or docs agent, its prompt stands in for the phase file: the findings (Step 5) or the failing tests (Step 4), the change to undo, or "docs updated, or none needed: <why>" are its Done-when items. It owns every file it lists in `Files changed`, minus pre-run files, the plan root and `<plan-dir>` (the **Commit** rules in § Report check, status and commit) and forbidden paths; an unlisted changed file is not committed and is recorded in `## Claude's calls`. Order for every prompt cook writes: plan.md's Global Constraints first (Step 3, fix and revert prompts, per the **Global Constraints** paragraph), then the task, then the Report contract (where used), then the two § Every prompt lines.

```
## Report contract (required)
Do not commit, stage, stash, reset or check out anything: the orchestrator commits your files.
If the phase file and the design do not answer a question that changes what you build, stop and
report NEEDS_CONTEXT instead of guessing. Decide small details yourself and list them under Rulings.
End your reply with this report, in this order:

STATUS: DONE | DONE_WITH_CONCERNS | BLOCKED | NEEDS_CONTEXT
Done when:
- <each "Done when" item, verbatim> — <evidence: file:line, or test name and result; "not done: <why>">
Files changed:
- <every path you created, modified or deleted>
Tests: `<exact command>` → <pass/fail counts; on failure the failing tests and first error lines>
       (or "none — <why no test applies>")
Rulings: <each choice the phase file did not settle: what you chose and why; or "none">
Concerns: <DONE_WITH_CONCERNS only: what may be wrong and where>
Needs: <BLOCKED: what stops you and the split or context you propose;
        NEEDS_CONTEXT: the question, the options you see, the one you would pick>
```

### Report check, status and commit

**Check** — the moment an agent returns, before any commit:
- `STATUS` must be present and every Done-when item must carry evidence. An item with no evidence, marked "not done", or a failing `Tests` line means the phase is not done.
- Exception: a test that already fails on the base. The implementer reports DONE_WITH_CONCERNS with the test name and the reason. Accept it when neither the test file nor the code the test covers is in the phase's diff. Step 4's `test-engineer` confirms it on the base, and the orchestrator records it in `## Claude's calls`.
- Re-hash each pre-run file outside the plan root that exists as a regular file (`git hash-object`; a deleted one counts as `deleted`) and compare with the baseline: the hashes recorded at the start of Step 3. After each check the current hashes become the new baseline. Keep the Step 3 start hashes as a separate start record that never moves.
- Compare `Files changed` with `git status --porcelain --untracked-files=all`, after removing the pre-run file list, the plan dir (`<plan-dir>`, wherever the plan root is) and the files other returned phases listed (for a fix batch, revert or docs agent, ownership is as in § Report contract):
  - A file the phase changed without listing it (seen in porcelain, or for a pre-run file by a hash change since the last check) belongs to the phase whose ownership covers it (including owners still running); with no single owner it is not committed and is recorded in `## Claude's calls`.
  - A file outside the phase's ownership: if no other phase owns it, commit it with the phase and record it. If another phase owns it, do not commit it; a fresh agent reconciles before Step 4.

**Status handling:** every re-dispatch below is a fresh agent of the same type and model with the original task, what is done, and the new input, as for a `PARTIAL` report (`subagent-patterns.md` § Agent Tool Pattern); never `SendMessage`. Each status names only its new input.
- **DONE:** commit.
- **DONE_WITH_CONCERNS:** a concern about correctness or scope → a fresh agent fixes it before the commit. Any other concern → commit, then pass the concern to the reviewer (Implementer reports) and to `## Claude's calls`.
- **BLOCKED:** never retry unchanged. Split the phase, or dispatch a fresh agent with more context. When splitting, write the new phase files and `plan.md` rows the way Step 2 adds a phase, `TaskCreate` the new phases and then `TaskUpdate` the original task to status `deleted` (`TodoWrite`: remove the item), tell each new agent which partial edits already in the tree belong to it, and record the split in `## Claude's calls`.
- **NEEDS_CONTEXT:** see below.
- **Not done:** re-dispatch with the gap as the new input.
- Partial edits of an unfinished phase stay uncommitted; the fresh agent continues from them.

**NEEDS_CONTEXT:**
- If the design or plan answers it: re-dispatch with the answer and its source.
- Otherwise, by how hard the decision is to change:
  - **Hard to change** — what the interview card would mark `reversible: false` (`../brainstorm-pro/references/html-interview.md`, card fields: data shape or migration, public API or contract with BE, anything users depend on), and anything hard to undo after a push: ask the user on the interview page. Dispatch every phase that does not depend on the answer BEFORE serving the page; dependent phases wait. After the answer, re-dispatch with the answer. The user's answer is not a `## Claude's calls` row.
  - **Everything else:** Claude rules, records it in `## Claude's calls`, and dispatches a fresh agent with the ruling.

**Commit** — the orchestrator makes one commit per phase as soon as it passes the check; phases returning together are committed in phase-number order:

```bash
git -C <repo> add -- <file> …
git -C <repo> commit -m "<subject>" -- <file> …
```
- Commit only the paths chosen in the check. Never `git add -A` or `git add .`. Never a path under the plan root (ck-plan SKILL.md § Plan Directory Resolution: `plans/`, else `ai_docs/`, else `docs/plans/`, in the repo being committed) or under `<plan-dir>` itself wherever it sits, a file with changes from before Step 3, or a path the user's rules forbid committing.
- Where the user's rules require a commit identity for a repo, add `-c user.name=… -c user.email=…` accordingly.
- On an `index.lock` error, wait a few seconds and retry. Never delete the lock file.
- Afterwards the phase's files are gone from `git status --porcelain --untracked-files=all`.
- A check that leaves nothing to commit (a phase that edits only pre-run files or files outside git, a check-only phase): the phase is `complete` once the check passes; record the reason in `## Claude's calls`.
- A phase that touches several repos gets one commit per repo.
- Subjects: `<ticket> - Phase N: <phase title>` (`Phase N: <phase title>` without a ticket; the ticket comes from the plan frontmatter or the branch name; follow the user's commit-message rules), `<ticket> - Fix test failures`, `<ticket> - Fix review findings (cycle N)`, `<ticket> - Revert <finding summary>`, `<ticket> - Apply review cleanup` (a cleanup-only batch), `<ticket> - Update docs`. The Step 4 fix batch, the Step 5 fix batch, the revert agent's change and the Step 6 docs are committed the same way.
- Cook's commits need no per-commit confirmation; only the push is asked (§ Step 6).

**Output:** `✓ Step 3: Implemented [N] phases via [M] sub-agent dispatches - [X/Y] tasks complete`

## Step 4: Testing

- **MUST** spawn a testing subagent: `Agent(subagent_type="test-engineer", prompt="<test command(s) + verification gate, per the bullets below>", description="Run tests")`. The prompt tells it to run the test command(s) and the project's verification gate (what its CLAUDE.md declares: lint, typecheck, `pnpm verify`, ...), and to report each command verbatim with pass/fail counts and the failing tests.
- It also re-runs on the Step 3 start commit any test an implementer reported as already failing, in a temporary detached worktree (`git worktree add --detach <scratch dir> <commit>`), never by switching the main checkout, and removes the worktree afterwards. Set it up as the setup bullet of the `Git worktrees` rule in `~/.claude/CLAUDE.md` says, and confirm only when the same assertion fails on the base.
- A test confirmed failing on the Step 3 start commit is exempt from the 100% rule here and in § After applying, and is recorded in `## Claude's calls`; if it passes on the base, it is a regression from this run and is treated as a failure (`debugger`).
- If failures: **MUST** spawn `debugger` subagent → fix dispatch → repeat. Fix dispatches (`debugger`/`executor`) end with <Report contract block, verbatim>; the orchestrator commits them (`<ticket> - Fix test failures`).
- This report is the reviewers' evidence (§ Review package).
- Tests cover happy path, edge cases, errors.
- **Forbidden:** fake mocks, commented tests, changed assertions, skipping subagent delegation.

**Output:** `✓ Step 4: Tests [X/X passed] - testing subagent invoked`

Report the test results and dispatch the Step 5 review in the same turn — do not stop for approval. Tests must be 100% green first (a confirmed pre-existing failure excepted); if they are not, fix them before proceeding.

## Step 5: Combined Review — sized by the diff (MANDATORY)

**Size check first.** Base = `git merge-base <base-branch> HEAD` (for a branch cook created through the worktree rule, `<base-branch>` is the remote ref it was cut from, § Step 3; when the work is committed on the base branch itself, the commit recorded at the start of Step 3). Run `git diff --numstat <base>..HEAD -- . ':(exclude,glob)**/tests/**' ':(exclude,glob)**/__tests__/**' ':(exclude,glob)**/*.test.*' ':(exclude,glob)**/*.spec.*'`; files with changes from before the run are not counted. A binary row (`-  -`) counts as a file with 0 lines. The diff is **small** when added + removed ≤ 80 lines AND ≤ 3 files; otherwise **large**. State the numbers in the Step 5 output line.

**Live check trigger.** For each changed repo, read the `## Live check` section of its root CLAUDE.md (the worktree's copy when cook works in one). An `### <area>` matches when `git diff --name-only <base>..HEAD` (no exclusions: reference images live under `tests/`) hits one of its `paths` globs. Any match turns the Runtime check on, with one `verifier` per repo that has matching areas. No `## Live check` section: add the `## Claude's calls` row "Runtime check: skipped (no ## Live check)". A section but no match: record nothing.

**Security trigger.** For each changed repo, run the command below. Test files, lockfiles and `*.md` are excluded (the size check's test exclusions, plus lockfiles and Markdown); only added lines (`+`, not `+++`) are searched, with one case-sensitive `grep -E`. Any output means the pattern list hit:

```bash
git -C <repo> diff -U0 <base>..HEAD -- . ':(exclude,glob)**/tests/**' ':(exclude,glob)**/__tests__/**' ':(exclude,glob)**/*.test.*' ':(exclude,glob)**/*.spec.*' ':(exclude,glob)**/package-lock.json' ':(exclude,glob)**/pnpm-lock.yaml' ':(exclude,glob)**/yarn.lock' ':(exclude,glob)**/Cargo.lock' ':(exclude,glob)**/*.md' | grep '^+' | grep -v '^+++' | grep -oE '[Pp]assword|[Pp]asswd|[Ss]ecret[A-Z_]|SECRET|[Aa]pi[_-]?[Kk]ey|API_KEY|[Cc]redential|jsonwebtoken|jwt\.(sign|verify)|[Oo][Aa]uth|bcrypt|argon2|passport\.|\b(authenticate|authorize|isAuthorized|hasPermission|requireAuth|checkPermission)\b|[Ss]et-[Cc]ookie|setCookie|res\.cookie\(|httpOnly|sameSite|crypto\.|createHash|createHmac|createCipher|randomBytes|Math\.random\(\).*(token|id|key)|(^|[^.[:alnum:]_])exec(Sync|File)?\(|\.exec(Sync|File)\(|\bcp\.exec\(|\bspawn(Sync)?\(|\beval\(|new Function\(|child_process|subprocess\.|os\.system\(|shell=True|\b(SELECT|INSERT|UPDATE|DELETE)\b.*\b(FROM|INTO|SET|WHERE)\b|\$queryRaw|\$executeRaw|\.raw\(|\.query\([[:space:]]*`|innerHTML|outerHTML|dangerouslySetInnerHTML|v-html|document\.write\(|bypassSecurityTrust|sendFile\(|createReadStream\(|path\.(join|resolve)\(.*req\.|req\.(body|query|params|headers|files)|request\.(GET|POST|FILES)|multer|formidable|busboy|res\.redirect\(|\bcors\(|Access-Control-Allow|pickle\.loads?\(|yaml\.load\(|unserialize\(|ObjectInputStream' | sort -u | head -5
```

The patterns are concrete code shapes, not common words, so a UI-only or README diff does not match (`update`, `delete`, `author`, `token` alone never do). They cover secrets and auth, crypto, command and code execution, raw SQL, unescaped HTML, file paths from outside, request input, network and redirects, and deserialization. Fix `grep -E` syntax if a pattern misbehaves, keeping its intent: a diff with `req.body` or `exec(` matches, a diff that only edits UI text or a README does not. A dependency manifest (`package.json`, `Cargo.toml`, `go.mod`, `requirements*.txt`, `pyproject.toml`) in `git diff --name-only <base>..HEAD` also matches, whatever the added lines say. A repo with a match gets **one Dispatch 4**, at any diff size. Record `## Claude's calls` "Security pass <repo>: on (matched: <up to 5 patterns>)" (when only a manifest triggered: "matched: manifest <file>"); when no repo matches, "Security pass: skipped (no pattern hit)".

| Diff | Dispatch |
|------|----------|
| Small | **One** `code-reviewer` with Dispatch 1/2's prompt, changed in three places: "Return TWO sections — both required, no exceptions" becomes "Return THREE sections — all three required, no exceptions"; a `### Cleanup (non-gating, no severity)` section is added, built from Dispatch 2/2's "Project conventions are binding" paragraph, the four lens blocks (R first, with the `Reuse searched:` line) and the Collapse block; and the prompt says a correctness defect a lens finds goes straight into Section B, never into Cleanup. It does NOT get Dispatch 2/2's role paragraph or its Reviewer evidence block (the single reviewer already has it from Dispatch 1/2's prompt) |
| Large | **Two** fresh `code-reviewer`s (three when N > 400, Dispatch 5) **in one message** so they run concurrently, as below |

Every conditional dispatch (3, 4, 5) joins the reviewers' message: Dispatch 3 when the Live check trigger matched, Dispatch 4 when the Security trigger matched (any diff size), Dispatch 5 when N > 400 (N = the added + removed lines the size check computed, summed over repos). Resulting reviewer count: small → 1; large with N ≤ 400 → 2; large with N > 400 → 3. Dispatch 4 agents are not counted in `[1|2|3]`; they are reported in the Security field.

| # | Agent | Lens | Gating? |
|---|-------|------|---------|
| 1 | `code-reviewer` | Section A plan-compliance + Section B bugs by severity | **YES** |
| 2 | `code-reviewer` | **Reuse + Simplification + Efficiency + Altitude** — one agent, four lenses, Reuse first | no |
| Runtime | `verifier` (Dispatch 3; one per repo with a matching area) | **Runtime check** — runs the declared `run` commands, looks at the images | **YES** on Runtime AC ❌ and BROKEN |
| 4 | `security-reviewer` (one per repo the Security trigger matched, any diff size) | **Security**, only the area the diff touches | **YES** on Critical/High |
| 5 | `code-reviewer` (one per review, N > 400) | **Bug-only**: Section B, no Section A; reads the same package as agent 1 | **YES** on Critical/High |

Agent 2 runs the four cleanup lenses of the `simplify` skill as a review-only sub-agent. Use `code-reviewer` for every reviewer: it is read-only (no Write/Edit), so no reviewer can violate the Step 3 gate. Fall back to `critic`, then `general-purpose`.

**Model:** dispatch every reviewer, and the Runtime `verifier`, with `model: "opus"` — this is the post-implementation verification pass.

**Why size the review:** on a small fix two reviewers cost several times what the executor did. A diff of a few lines gives the cleanup lenses little to find, so one reviewer holding all of it is enough; the second agent pays off only when there is enough code for the lenses to work on.

**Why the four cleanup lenses share one agent:** they work off the same working set — the changed files, the mechanism beneath them, and the shared modules they could have used — and their fixes subsume each other. Copied code is both a Reuse finding ("call the existing helper") and a Simplification finding ("this duplicates X"). The Altitude fix routinely absorbs a Simplification and an Efficiency finding: repair the shared mechanism and the special cases, the duplication and the redundant work all vanish together. One agent holding all four can report "these are one change"; isolated agents cannot, and the orchestrator — which sees only their summaries, not the code — collapses them badly.

**Why Reuse shares the cleanup agent:** a separate Reuse agent searches no more than the cleanup agent, reads many of the same files, and about a third of its findings duplicate Simplification findings the orchestrator must then dedup. Reuse findings are the highest-value ones — they **delete** code — so the merged prompt runs the Reuse pass first and requires a `Reuse searched:` line, which keeps that search from being skipped.

**Why not one agent per lens like `simplify` does:** `simplify` dedups **and applies** the fixes in the same head, so the cross-lens collapse just moves from review time to apply time. Cook forbids that (Step 5's **Forbidden** line below: fixes are always dispatched to a sub-agent), so in cook the collapse would land in the orchestrator working from summaries — the weakest possible place. One cleanup reviewer keeps the synthesis where the code understanding is.

**Why a separate security pass, and a second bug finder only past 400 lines:** security is the specialist role with the strongest evidence (a general reviewer splits its attention; OWASP and Anthropic both review it on its own). Independent extra passes raise recall but not precision, so the Finding check stays the filter, and a second bug finder pays off only when the diff is more than one review can hold. Debate between agents and wide fan-out did not beat one reviewer, so nothing more is added.

**Why one dispatch instead of two steps:** the reviewers run concurrently, so a large diff costs one reviewer's wall-clock time and one gate. The cost is that gating and non-gating findings arrive together — § Verdict below is what keeps them from turning to mush. Read it before acting on any finding.

**Why quality is a separate lens from bugs:** agent 2 is looking at reuse/complexity/efficiency/depth, NOT correctness. Agent 1 owns bugs. Do not let the cleanup agent argue a correctness defect — if it does, re-file it under Section B severity and treat it as gating.

### Review package

Write the package after Step 4 is green, right before dispatching Step 5. `<base>` is the size check's Base, computed per repo. For each repo:

```bash
mkdir -p <plan-dir>/review
{ echo "## Repo <path>"; git -C <repo> log --oneline <base>..HEAD; git -C <repo> diff --stat <base>..HEAD; git -C <repo> diff -U10 <base>..HEAD -- . ':(exclude,glob)**/package-lock.json' ':(exclude,glob)**/pnpm-lock.yaml' ':(exclude,glob)**/yarn.lock' ':(exclude,glob)**/Cargo.lock'; } > <plan-dir>/review/review-00.diff   # first repo
{ echo "## Repo <path>"; git -C <repo> log --oneline <base>..HEAD; git -C <repo> diff --stat <base>..HEAD; git -C <repo> diff -U10 <base>..HEAD -- . ':(exclude,glob)**/package-lock.json' ':(exclude,glob)**/pnpm-lock.yaml' ':(exclude,glob)**/yarn.lock' ':(exclude,glob)**/Cargo.lock'; } >> <plan-dir>/review/review-00.diff   # each further repo
```
- Lockfiles appear only in `--stat`. Snapshots and other generated files stay in the diff.
- A plan that touches several repos goes into one file: write it with `>` for the first repo and `>>` for each further repo, each section starting with `echo "## Repo <path>"` (inside the braces, before the `git log`).
- `review-00.diff` ends with the working-tree diff of every changed file left uncommitted (pre-run files edited by the run, files no phase owns; a re-review package: below): `git -C <repo> diff -U10 HEAD -- <file>`, or `git -C <repo> diff --no-index -U10 /dev/null <file>` for an untracked file (exit code 1 is expected), under a header saying this diff is not committed (and, for a pre-run file, includes edits made before cook ran). A pre-run file outside the plan root counts as edited by the run when its hash differs from the Step 3 start record. For env/secret files or paths the user's rules forbid copying, write only `<path>: edited, not committed, diff omitted (secrets)`.
- A file outside any git repo cannot be committed, so the package copies its full content under the header "no diff: not in a git repo".
- Re-review: before each fix batch that contains a blocking fix (the only batch a re-review follows; a cleanup-only batch needs neither `FIX_BASE` nor a package) record `FIX_BASE` = `git rev-parse HEAD` (written down literally) for every repo the batch can touch, like Base. After re-verify and any revert, write `review-NN.diff` from `FIX_BASE..HEAD`, and append only the uncommitted files the fix batch changed (listed in its report, or attributed to it by the check), not every uncommitted file of the run; NN is the cycle the fix batch opens, i.e. the value after review-cycle.md's `cycle++`: the first review reads `review-00.diff`, the first fix batch is `cycle 1` and its re-review reads `review-01.diff`.

Reviewer evidence block — pasted into Dispatch 1/2 (the small path uses that same prompt), into Dispatch 2/2's role paragraph, into Dispatch 4 and Dispatch 5 and into the scoped re-review prompts (gating and Dispatch 4), replacing every "Diff under review" paragraph. Templates refer to it as `<Reviewer evidence block, verbatim, with review-NN.diff ...>`:

```
## Diff under review
Read <plan-dir>/review/review-NN.diff once. It holds the commit list, the stat and the full diff
with 10 lines of context for <base>..HEAD, and it is your view of the change: do not re-run
git diff, git log or git status. Read a changed file in full only when a hunk you must judge is
cut off, and say so.

## Evidence already gathered: do not repeat it
<Step 4 report: each command verbatim and its result; for a re-review, the re-verify commands
and results>
These ran on this exact HEAD. The implementers' Tests lines in their reports ran earlier, on
their own phase. Do not re-run the test suite, lint, typecheck or diagnostics, even where your
agent definition asks for them. Run one focused test only when the code raises a specific doubt
that no run above answers, and name it in your report.

## Do not trust the reports
Treat the implementer reports as unverified claims. Check each claim, and each Done-when
evidence line, against the package. A stated rationale ("kept it simple", "per YAGNI") never
lowers a finding's severity.

## Outside the diff
Read code outside the diff only to check a risk you can name (the callers of a changed
contract, the other users of a shared helper, an existing helper the diff could reuse), one
focused check per risk. End with `Checked outside the diff: <risk → what you read>` or `none`.
When something cannot be verified from the diff and the evidence, write
`⚠️ CANNOT VERIFY: <what> — <what would settle it>` instead of searching further; the
Finding check settles it.

You are read-only: do not change the working tree, the index, HEAD or any branch.
```

- For the cleanup reviewer, Lens R's search counts as a named risk. The `Reuse searched:` line stays.
- Give a reviewer only the plan, the package, the implementer reports and the evidence, as they are. Never tell a reviewer which findings are known, what to skip, or how severe something is.
- Every `⚠️ CANNOT VERIFY` line goes to the Finding check (§ Finding check below); do not read code to settle it yourself.

### Dispatch 1/2 — compliance + bugs (gating)

```
Agent(
  subagent_type="code-reviewer",
  description="Combined compliance + quality review",
  prompt="""
  Dual-section review of the implementation against the plan.

  ## Plan files (authoritative)
  - <plan-dir>/plan.md  (carries the approved design's Acceptance Criteria)
  - <plan-dir>/design.md  (the approved design, when cook wrote it)
  - <plan-dir>/spec.md  (only if the plan was authored outside cook and one exists)
  - <plan-dir>/phase-01-*.md, phase-02-*.md, ... (list ALL phase files verbatim)

  ## Implementer reports
  <paste each phase sub-agent's final report>

  <Reviewer evidence block, verbatim, with review-00.diff>

  ## Return TWO sections — both required, no exceptions

  ### Section A — Plan Compliance
  For every § Acceptance Criteria checkbox in plan.md (or spec.md's § Done criteria /
  Acceptance Criteria if present)
  AND every phase "Done when" item:
  AND, when plan.md has a § AC Traceability table, every row whose Status is `in scope`:
  take the AC text from <plan-root>/jira/<KEY>.md (not the plan's wording) and check that
  the code does exactly that, including the UI text, labels and audit wording the AC quotes.
  AND, when plan.md has a § Review Focus with lines (not "None found"), every line: check that the
  code behaves as the line says for that input or condition, and that the test it names exists and
  passed in the Step 4 evidence.
    1. List the criterion verbatim.
    2. Mark ✅ / ❌ MISSING / ❌ WRONG / ⚠ EXTRA.
    3. Cite file:line proving the verdict.
  List table rows with Status `deferred`, `jira-unclear` or `out of scope` with their status and
  no verdict; they do not count against "all ✅".
  This section MUST be exhaustive — every AC, no skips. Also flag work
  that lives outside the file ownership declared in the plan.
  Plan gaps (non-gating): List cases the change clearly affects that plan.md, the phase files and
  the design/spec do not mention (an input, a branch, a platform, a state). Each: the case, file:line
  where the code meets it, and what happens today. Non-gating: do not mark them ❌.

  ### Section B — Code Quality (severity-rated)
  Standard severity-rated review of the diff:
    - **Critical:** security, correctness defects, OWASP, data loss, crashes
    - **High:** logic bugs, missed edge cases, regressions
    - **Medium:** maintainability, naming, duplication, SOLID/design concerns, weak tests
    - **Low:** nits, style, comment quality
  For each finding, cite file:line and propose a concrete fix.
  Not blocking findings: issues already present at <base> in code the diff did not change (report
  them under **Pre-existing**, no severity); what the Step 4 lint/typecheck/test evidence already
  covers; style nits; code with a deliberate lint suppression and a reason. Every Critical/High must
  carry evidence: a failing test, a command with its output, or the code path step by step with
  file:line.

  ## Final verdict
  - ✅ APPROVED — Section A all ✅, Section B has no Critical and no High
  - ❌ CHANGES REQUIRED — list specifically what blocks approval and why
  """
)
```

Fill `<plan-root>` with the absolute plan root that holds `jira/` (jira-snapshot.md § File: in a worktree, the main checkout's), here and in § Scoped re-review.

### Dispatch 2/2 — cleanup lenses (non-gating)

Large diff only: same message as dispatch 1, with the same plan files, the same `## Implementer reports` section as Dispatch 1/2 and the same review package, plus the role paragraph, the conventions paragraph and all four lens blocks below. (The small path is defined once, at the dispatch table above.) It returns findings as `file`, `line`, one-line `summary`, and **the concrete cost** — what is duplicated, wasted, or made harder to maintain — plus the `Reuse searched:` line. No severity ratings; these are not bugs.

Role paragraph (agent 2 only):

```
  Quality review of the diff below — you are improving code quality, NOT hunting
  for correctness bugs. Another reviewer owns bugs; do not duplicate that work.
  If you believe you found a real correctness defect (wrong output, crash, data
  loss, security hole, or work that fails outright with realistic data rather
  than merely wasting it), say so explicitly and label it OUT-OF-LENS rather
  than reporting it as a cleanup finding.

  <Reviewer evidence block, verbatim, with review-00.diff>
```

Conventions paragraph (shared with the small path's Cleanup section):

```
  ## Project conventions are binding
  Read the repo's CLAUDE.md / AGENTS.md FIRST. A "simplification" that breaks a
  documented invariant is not a finding — it is a defect you would be
  introducing. Some invariants look redundant on purpose and say so in prose.
  When a convention and your lens disagree, the convention wins; report the
  tension instead of a fix.

  Return findings only. Do NOT edit any file.
```

Lens blocks (all four, in this order):
```
  ## Lens R: Reuse — do this pass first
  Flag new code that re-implements something the codebase already has. Grep the
  shared/utility modules and the files adjacent to the change, and NAME the
  existing helper to call instead — a finding without a named replacement is not
  actionable, so drop it.

  Search before you start the other lenses: the shared libs, the sibling
  modules, and the barrel/index files the changed code could have imported from.
  Reading the diff alone is not a Reuse pass. Your report MUST contain a line
  `Reuse searched: <modules and directories you checked>`, whether or not you
  found anything.

  ## Lens A: Simplification
  Flag unnecessary complexity the diff adds: redundant or derivable state,
  copy-paste with slight variation, deep nesting, dead code left behind. Name
  the simpler form that does the same job.

  ## Lens B: Efficiency
  Flag wasted work the diff introduces: redundant computation or repeated I/O,
  independent operations run sequentially, blocking work added to startup or hot
  paths. Also flag long-lived objects built from closures or captured
  environments — they keep the entire enclosing scope alive for the object's
  lifetime, a leak when that scope holds large values; prefer a class/struct
  that copies only the fields it needs. Name the cheaper alternative.

  ## Lens C: Altitude
  Check that each change fixes the root cause at the right depth rather than
  patching a symptom with a fragile bandaid. Special cases layered on shared
  infrastructure are a sign the fix is not deep enough — prefer the simpler,
  more general change to the underlying mechanism over adding special cases, and
  name that change.

  ## Collapse before you report — this is why you hold all four lenses
  These lenses overlap on purpose. Copied code is both a Reuse and a
  Simplification finding; an Altitude fix often removes a Simplification and an
  Efficiency finding. Before returning, merge findings that are ONE change and
  say so explicitly: "Lens A #2 and Lens B #1 are the same fix as Lens C #1 —
  repairing <mechanism> removes both." Report the change once, list what it
  subsumes, and do NOT also report the subsumed findings separately.

  Reuse and Altitude outrank Simplification and Efficiency. If a Simplification
  or Efficiency fix would polish code that Reuse says to replace with an
  existing helper, or that Altitude says should be deleted or generalised away,
  drop it — applying it is wasted work and makes the code look intentional,
  which is harder to delete later.

  If that higher fix changes behaviour or reaches beyond the diff, the
  orchestrator may skip it. Then put the smallest in-diff fix for the same
  problem under it as `Fallback:` instead of dropping it.

  Tag every finding with its lens (R / A / B / C) so the orchestrator can bucket it.
```

### Dispatch 3 — runtime check (gating)

Runs only when the Live check trigger matched (§ Step 5 above), one `verifier` per repo with matching areas, in the same message as the reviewer(s). On a re-run, add a `## Findings the batch fixed (verbatim)` section, use `review-NN.diff` and `<base>` = FIX_BASE, and return RESOLVED / NOT RESOLVED per Runtime finding. Agent definition `agents/verifier.md` is overridden by the prompt below.

```
Agent(
  subagent_type="verifier",
  model="opus",
  description="Runtime check",
  prompt="""
  Runtime check of the change: run the declared live-check commands and look at what they produce.

  Your agent definition's investigation protocol, approval rule and output format do not apply here:
  run only the `run` commands below, and report in the format below.

  ## Plan files (authoritative)
  - <plan-dir>/plan.md  (carries the approved design's Acceptance Criteria)
  - <plan-dir>/design.md  (the approved design, when cook wrote it)
  - <plan-dir>/spec.md  (only if the plan was authored outside cook and one exists)
  - <plan-dir>/phase-01-*.md, phase-02-*.md, ... (list ALL phase files verbatim)

  ## Implementer reports
  <paste each phase sub-agent's final report>

  ## Live check areas that matched (verbatim from the repo's CLAUDE.md)
  <the matching `### <area>` blocks>

  ## Diff
  Base: <base>. Read <plan-dir>/review/review-NN.diff once; it is your view of the change.
  Step 4 evidence, for reference only: <Step 4 report>

  <the "Do not trust the reports" and "Outside the diff" parts of the Reviewer evidence block, verbatim;
  NOT its "Evidence already gathered" part, and give the repo path `<repo path>` the run commands start from

  ## Rules
  - Run each `run` command first, from the repo root unless the command says otherwise.
  - A run command that fails: re-run it at <base> exactly as § Step 4 re-runs a pre-existing failure (same worktree setup per the Git worktrees rule, same-assertion rule: confirm only when the same assertion fails on the base); a confirmed one goes under Pre-existing, not BROKEN.
  - Never set `UPDATE_SNAPSHOTS`. Never run any command other than the `run` commands and the git commands named in these rules; build output and generated images the `run` commands write are expected. Never run
    anything that shows a window or activates an app.
  - Compare each committed reference image changed in the diff with its base version
    (`git show <base>:<path>`). Generated images with no committed reference are new: view them as new.
  - Open only images for screens the diff touches (the `look at` globs).
  - Do not dispatch subagents. You are read-only: do not change the working tree, the index, HEAD or any branch.

  ## Return
  ### Runtime AC
  Each AC / phase Done-when that is visible in the images or the run output: ✅ / ❌ WRONG /
  ❌ MISSING / ⚠ NOT VISIBLE, with the image path.
  ### Defects
  - BROKEN: a `run` failure caused by the diff, a crash or hang, or a visual defect tied to a specific
    AC or element AND naming the image region.
  - COSMETIC: every other visual defect.
  Each with image, region and suspect file:line.
  ### Pre-existing
  Each `run` failure confirmed at <base>, with the command and the failing assertion.
  ### Commands run
  One `Commands run: <command> → <result>` line per command.
  ### Verdict
  APPROVED (no ❌, no BROKEN) or CHANGES REQUIRED.
  """
)
```

### Dispatch 4 — security (gating)

Runs only when the Security trigger matched (§ Step 5 above), one agent per matching repo, at any diff size, in the same message as the reviewer(s). Agent definition `agents/security-reviewer.md` is overridden by the prompt below; when that agent is missing, fall back per `subagent-patterns.md` § Agent Name Mapping ("Security review (Dispatch 4)") with the same prompt.

```
Agent(
  subagent_type="security-reviewer",
  model="opus",
  description="Security review",
  prompt="""
  Security review of the change: look only for vulnerabilities the diff introduces. Not ordinary bugs,
  not style. Another reviewer owns those.

  This prompt overrides the <Output_Format> and the investigation protocol of your agent definition:
  report in the format below. You may run at most one dependency audit command, and only when a
  dependency manifest changed in the diff; run nothing else.

  ## Repo in scope
  <repo path>. Review only this repo's sections of the package. The patterns that matched: <list>.

  ## Plan files (authoritative)
  - <plan-dir>/plan.md  (carries the approved design's Acceptance Criteria)
  - <plan-dir>/design.md  (the approved design, when cook wrote it)
  - <plan-dir>/spec.md  (only if the plan was authored outside cook and one exists)
  - <plan-dir>/phase-01-*.md, phase-02-*.md, ... (list ALL phase files verbatim)

  ## Implementer reports
  <paste each phase sub-agent's final report>

  <Reviewer evidence block, verbatim, with review-00.diff>

  ## Hard exclusions
  Do not report: denial of service or missing rate limiting; theoretical races; files used only by
  tests; missing hardening with no concrete exploit path; issues already present at <base> in code the
  diff did not change (list them under **Pre-existing**, no severity).

  ## Severity
  - **Critical:** remotely exploitable, data exposure, authentication bypass
  - **High:** exploitable under realistic conditions
  - **Medium:** hardening that should be added
  - **Low:** notes
  Every Critical/High must carry the exploit path: attacker-controlled input → each step with
  file:line → the sink. Each finding: severity, file:line, exploit path, concrete fix.

  ## Return
  ### Security findings
  ### Pre-existing
  ### Open Questions
  A Critical/High you could not confirm, with what would settle it.
  ### Final verdict
  APPROVED (no Critical, no High) or CHANGES REQUIRED.
  """
)
```

### Dispatch 5 — bug-only (gating)

Runs only when N > 400 (§ Step 5 dispatch table), once per review, in the same message as agent 1 and agent 2. It reads the same package as agent 1 and is not told what agent 1 finds. Prompt: Dispatch 1/2's prompt with Section A and Plan gaps removed, the opening line "Bug-only review. Another reviewer checks plan compliance; you look only for correctness defects. Review independently.", a correctness-only severity scale (Critical and High as in Dispatch 1/2; Medium = an edge-case defect with limited impact; no Low; no maintainability, naming, duplication, SOLID, style or test-quality categories, because agent 2 owns those), and a verdict without the Section A clause. The Return header becomes "## Return — Code Quality (severity-rated)". Dispatch 5 Mediums are counted with Section B's Mediums; on dedup, compare only Critical/High. `subagent_type="code-reviewer"`, `model="opus"`.

### Verdict — gating vs non-gating

Wait for every reviewer, then split the findings. This split is the whole point of the step; do not blend them into one score. Run the Finding check (§ Finding check) first: only CONFIRMED findings enter a blocking bucket below, Section A ❌ included.

| Bucket | Source | Effect |
|--------|--------|--------|
| **Blocking** | Section A any ❌ | **Non-overridable once CONFIRMED** (§ Finding check). Dispatch a fix sub-agent or abort. Nothing else. |
| **Blocking** | Section B Critical or High | Dispatch a fix sub-agent, cycle++ |
| **Blocking** | Dispatch 4 or Dispatch 5 Critical or High | Like Section B: dispatch a fix sub-agent, cycle++ |
| **Blocking** | Runtime AC ❌ (Dispatch 3) | Like Section A: dispatch a fix sub-agent, cycle++ |
| **Blocking** | Runtime BROKEN | Graded High: dispatch a fix sub-agent, cycle++ |
| **Non-blocking** | Pre-existing (a reviewer's Pre-existing section, Dispatch 3's, 4's or 5's Pre-existing, or a Finding check REFUTED "pre-existing") | No severity, never gates; listed under `## For you to decide` |
| **Non-blocking** | Runtime COSMETIC | Apply-or-skip-with-reason, like cleanup; never increments the cycle counter |
| **Non-blocking** | Runtime `⚠ NOT VISIBLE` | Record "AC checked by tests only" in `## Claude's calls` |
| **Non-blocking** | Section B Medium / Low, and Dispatch 4/5 Medium / Low | Apply what is worth applying; record each skip and why in `## Claude's calls` |
| **Non-blocking** | Agent 2, or the Cleanup section of the single reviewer (all four lenses) | Same — apply-or-skip-with-reason. **Never** blocks Step 6, **never** increments the cycle counter |

**Dedup across every report before applying.** The cleanup reviewer has already collapsed its own four lenses; do not undo that by re-splitting its merged findings. Findings pointing at the same line or the same mechanism collapse into one; when a cleanup lens and Section B overlap, keep Section B's (it carries the severity that drives the gate). The same defect reported by Section B, Dispatch 4 and Dispatch 5: keep the higher grade (Section B's on a tie); whenever Dispatch 4 reported the defect, the kept copy is marked "also: Dispatch 4". A Runtime finding and a Section B finding on the same defect: keep the higher grade (BROKEN = High, COSMETIC below Low), Section B's on a tie. When you skip a cleanup finding for behaviour change or scope and it carries a `Fallback:`, judge the fallback on its own.

**Apply blocking and non-blocking fixes in the SAME dispatch**, blocking first. Tell the applier that blocking fixes take precedence and to **drop any cleanup finding that the blocking fix already resolved or made stale** — otherwise it patches code that no longer exists.

Applier: `code-simplifier` for a cleanup-only batch (it is purpose-built for this and preserves behaviour), `executor` for anything containing a blocking fix, `debugger` when the blocking fix needs root-cause work first. Dispatch with `model: "sonnet"`. Its prompt carries the findings verbatim and the package path (`<plan-dir>/review/review-NN.diff`), and ends with <Report contract block, verbatim>. Record `FIX_BASE` before dispatching a batch with a blocking fix (§ Review package). Every batch is committed after it returns and passes § Report check, status and commit: its files (`<ticket> - Fix review findings (cycle N)`; N is the cycle the fix batch opens; `<ticket> - Apply review cleanup` for a cleanup-only batch).

### Finding check

Runs after every review pass (cycle 0 and each re-review) when there is at least one of: a Section A ❌, a Section B Critical/High, a Dispatch 4/5 Critical/High, a Runtime AC ❌ or BROKEN, a Critical/High under a reviewer's Open Questions, a `⚠️ CANNOT VERIFY` line. Otherwise skip it. One `verifier` checks the whole batch. On a re-review, the inputs are its new Critical/High issues (and new Runtime AC ❌ / BROKEN); a NOT RESOLVED finding keeps its earlier CONFIRMED status and is not re-checked.

```
Agent(
  subagent_type="verifier",
  model="opus",
  description="Finding check",
  prompt="""
  Check each reported finding below against the code. Your agent definition's investigation protocol,
  approval rule and output format do not apply here: check only the items below, and report in the
  format below.

  ## Items (verbatim from the reviewers)
  <Section A ❌ items, Section B and Dispatch 4/5 Critical/High, Runtime AC ❌ / BROKEN, Critical/High under Open
  Questions, `⚠️ CANNOT VERIFY` lines; numbered>

  ## Diff and plan
  Base: <base>. Read <plan-dir>/review/review-NN.diff once.
  Plan files: <plan-dir>/plan.md, design.md, spec.md (if any), phase-01-*.md, ... (list ALL verbatim)

  ## Rules
  - For each item, read the code at its file:line and the evidence the reviewer gave.
  - Run at most one narrow test or command per item, only when reading cannot settle it.
  - Do not look for new findings. Do not propose alternative fixes. Do not dispatch subagents.
  - Never run anything that shows a window or activates an app; never set UPDATE_SNAPSHOTS. For a Runtime item, re-run only that area's declared run command.
  - You are read-only: do not change the working tree, the index, HEAD or any branch.

  ## Return, per item
  - CONFIRMED: the final grade (kept or lowered) and the reason.
  - REFUTED: the counter-evidence with file:line. An issue already present at <base> in code the diff
    did not change is REFUTED with the reason "pre-existing".
  - UNCLEAR: what is missing to decide.
  """
)
```

Using the result: CONFIRMED → the bucket its final grade puts it in (Section A ❌, Section B or Dispatch 4/5 Critical/High, Runtime AC ❌, BROKEN block; lower grades are non-blocking). REFUTED and UNCLEAR → `## Claude's calls` (item, result, reason). REFUTED "pre-existing" → `## For you to decide` (Pre-existing) instead. A Runtime BROKEN with a visual defect that names no image region is lowered to COSMETIC by the check; a crash, hang or failing `run` command is not.

### After applying — re-verify (MANDATORY)

Cleanup edits change working code, so the step is NOT done when the fixes land:

1. Re-run Step 4's test command. Must be back to 100%.
2. Run the project's own verification gate if it declares one — the command its CLAUDE.md says must stay green (`pnpm verify` in talos-v2). Lint + typecheck + unit tests passing is **not** the same thing; a repo-level gate catches invariant violations that neither reviewer sees.
3. If either fails, the cleanup caused it. Dispatch a fresh agent (ending with <Report contract block, verbatim>) that undoes only the offending finding's change rather than layering a fix on it; commit it as `<ticket> - Revert <finding summary>`; record the finding as skipped in `## Claude's calls`.

Skipping this is how a "quality pass" ships a regression. `simplify` on its own has no verification phase — that gap is closed here, not inherited.

**Cycle (max 3, hard):** as defined in `review-cycle.md`; no fourth blocking fix batch is ever opened, and a late re-review run by the audit below does not open one. **Re-dispatch only the gating reviewer** (agent 1, or the single reviewer without its Cleanup section) on every re-review — the cleanup lenses run **once**, on the first pass. Dispatch 3 is re-dispatched too, scoped to the fixed Runtime findings and the changed images, only when `git diff --name-only FIX_BASE..HEAD` hits a matching `paths` glob; at most one Runtime check per cycle. Dispatch 4 is re-dispatched too, scoped, once per cycle at most, for each repo whose fix batch held a finding Dispatch 4 reported (a dedup copy kept under Section B and marked "also: Dispatch 4" counts); with the prompt "Scoped re-review of Dispatch 4" below. Dispatch 5 never re-runs: its fixed findings go into the gating re-review's "Findings the batch fixed". Re-running them per cycle repeats the review cost for findings you already hold.

**Thrash:** when a re-review marks a finding NOT RESOLVED, or two consecutive re-reviews both return CONFIRMED blocking findings (Runtime BROKEN included) in the same function, the next fix batch goes to `debugger`: find the root cause, write a failing test that reproduces it first, then fix. Record the routing in `## Claude's calls`.

**Audit before Step 6:** every committed "Fix review findings (cycle N)" batch must have `review-NN.diff` and a re-review report. A missing one: write the package and run the re-review now, without opening a fourth batch.

Scoped re-review (both diff sizes) — replaces Dispatch 1/2 on every re-review (cycle > 0):

```
Agent(
  subagent_type="code-reviewer",
  description="Scoped re-review",
  prompt="""
  Scoped re-review of a fix batch. Do not re-review the rest of the change and
  do not re-run Section A over criteria the fix did not touch.

  ## Findings the batch fixed (verbatim)
  <paste each blocking finding; when plan.md has an AC Traceability table, its Section A ❌ rows
  included, with their AC text from <plan-root>/jira/<KEY>.md>

  ## Earlier cycles
  <for each earlier fix cycle: the findings it fixed and a summary of each fix, verbatim from the
  fix-batch reports; "None" in cycle 1. Do not suggest a fix that already failed.>

  <Reviewer evidence block, verbatim, with review-NN.diff, <base> = FIX_BASE, and the re-verify evidence>

  ## Return
  - For each finding above: RESOLVED / NOT RESOLVED, with file:line.
  - New issues only in the changed lines, graded on Dispatch 1/2's
    Critical / High / Medium / Low scale, each with file:line and a fix.
    Every Critical/High must carry evidence: a failing test, a command with its output, or the code path step by step with file:line.
  - Final verdict as in Dispatch 1/2: APPROVED (every finding RESOLVED, no new
    Critical or High) or CHANGES REQUIRED.
  """
)
```

Scoped re-review of Dispatch 4 (security) — runs per the Cycle paragraph, in the same message as the gating re-review. Same template as the Scoped re-review above (keeping "## Earlier cycles"), with `subagent_type="security-reviewer"` and `model="opus"`, "Findings the batch fixed" limited to the security findings the batch fixed for that repo, no Section A, and new issues graded on Dispatch 4's scale with an exploit path for every Critical/High. The prompt keeps the sentence "This prompt overrides the <Output_Format> of your agent definition" as its second line. The verdict is Dispatch 4's: APPROVED when every finding is RESOLVED and there is no new Critical or High.

**Forbidden:** patching code in-line based on the review. Fixes are always dispatched to a sub-agent. Running the cleanup lenses more than once per cook run. Running the Runtime check more than once per cycle. Running Dispatch 4 more than once per cycle. Running Dispatch 5 after cycle 0. Opening a fourth blocking fix batch. Sending a blocking finding to a fix batch before the Finding check CONFIRMED it. Letting a cleanup finding block Step 6. Telling a reviewer which findings are known, what to skip, or how severe something is.

**Output:** `✓ Step 5: Review ([N] lines / [M] files → [1|2|3] reviewer[s]) — Section A [✅|❌ N gaps] / Section B [N Critical, N High, N Medium, N Low] / Security [skipped|✅|N Critical, N High, N Medium, N Low] / Verified [N confirmed, N refuted, N unclear] / Runtime [skipped|✅|❌ N AC, N broken, N cosmetic] / Cleanup [N applied, M skipped] — re-verify [✅|❌] — [Approved|Awaiting fix]`

Dispatch 5 findings are counted in Section B's numbers; Dispatch 4's in Security; Dispatch 4 agents are not counted in [1|2|3].

## Step 6: Finalize

**MANDATORY subagents (NON-NEGOTIABLE):**
1. **MUST** spawn these subagents in parallel:
   - `Agent(subagent_type="executor", prompt="Run full sync-back for [plan-path]: reconcile all completed Claude Tasks with all phase files, backfill stale completed checkboxes across every phase, then update plan.md frontmatter/table progress. Do NOT only mark current phase.", description="Update plan")`
   - `Agent(subagent_type="writer", prompt="Update docs for changes. <Report contract block, verbatim>", description="Update docs")`
2. Sync-back MUST include:

### Status Sync (Finalize)

There is no status CLI — every update is a plain `Edit`. Two places must agree:

| Where | What changes |
|-------|--------------|
| `phase-XX-*.md` checkboxes | `[ ]` → `[x]` for each completed step (Todo List items in older plans) |
| `plan.md` `## Phases` table | that phase's **Status cell only** — `Pending` → `In Progress` → `Complete`. Preserve table structure; never rewrite the whole table |
| `plan.md` frontmatter | `status:` = `in-progress` while any phase is open, `completed` when all are `Complete` |

**Derive status from the checkboxes, not from memory.** A phase is `Complete` only when every checkbox
in its file is ticked (a file with no box: when its task is complete). Re-read the phase file before writing its row.
   - Sweep all `phase-XX-*.md` files in the plan directory.
   - Mark every completed item `[ ] → [x]` based on completed tasks (including earlier phases finished before current phase).
   - Update `plan.md` status/progress (`pending`/`in-progress`/`completed`) from actual checkbox state.
   - Return unresolved mappings if any completed task cannot be matched to a phase file.
3. Use `TaskUpdate` to mark Claude Tasks complete after sync-back confirmation.
4. Onboarding check (API keys, env vars).
5. Commit the files the writer lists under `Files changed` (`<ticket> - Update docs`, § Report check, status and commit), never the plan root or `<plan-dir>` (the **Commit** rules in § Report check, status and commit).
6. Squash the run, per repo: one commit replaces every commit cook made since the Step 3 start commit (phases, fix batches, reverts, cleanup, docs), so the branch gets one commit per run while review still had the per-phase history. Skip it, with a `## Claude's calls` row giving the reason, when `<start>..HEAD` holds fewer than two commits, when any of them is already on a remote (`git -C <repo> branch -r --contains <oldest commit of the range>` prints something), when the range holds a merge commit (`git rev-list --merges <start>..HEAD` prints something), or when the user's rules forbid rewriting the branch. Write down the current HEAD literally as `<old HEAD>`. Write the message file first (in the scratchpad, not the repo), then run:
   ```bash
   node ~/.claude/skills/cook/scripts/squash.mjs <repo> <start> <msg-file> [--check] [--ticket <ID|none>] [--name <user.name> --email <user.email>]
   ```
   The script builds the commit from HEAD's tree and moves the branch to it without touching the index or the working tree (files left uncommitted, pre-run files included, stay exactly as they were); raw `git commit-tree` is blocked by a hook. `--check` first is optional: it validates the message and writes nothing. Pass `--name`/`--email` (both) where the user's rules require a commit identity. The script requires the subject to start with `<ID> - ` when the branch name holds a ticket id; pass `--ticket <ID>` to require another id, or `--ticket none` for no ticket rule, when the user's rules or the branch name do not fit that subject. Exit codes: 0 = squashed (stdout `SQUASHED <K> commits into <short hash>` and an `UNDO:` line: record both); 2 = the message breaks a rule (one `MSG <line>: <problem>` line each): fix the message file and run again; 3 = skipped (`SKIP: <reason>`): record the reason; 1 = usage or git error: report it.
   The message file (in the scratchpad, not the repo), following the user's commit-message rules for ticket format, language and attribution trailers; the 1-6 bullets are required even when those rules call a body optional: subject `<ticket> - <plan title>` (`<plan title>` without a ticket; an imperative sentence), a blank line, a 1-3 sentence why paragraph from the plan's goals/overview (and spec.md/design.md when present; omitted rather than invented when the plan has none, together with its blank line; written in English unless the user's commit-message rules say otherwise, and summarising the plan rather than copying its sentences), a blank line, 1-6 `- <change>` bullets (continuation lines indented two spaces) describing what changed by content, not by phase, taken from the plan and `git -C <repo> diff <start> <old HEAD>` (its `--stat` shows which files the bullets must cover; each repo uses its own diff), then a blank line and the attribution lines the session requires. Keep the subject at most 72 characters where the title allows and wrap the body at 72 columns; no phase, fix-batch, revert, review-cleanup or docs-commit lines; state only what the plan and diff show. Add a `## Claude's calls` row "Squashed K commits into <new short hash>; undo: the `UNDO:` line".
7. Ask on the interview page (`../brainstorm-pro/references/html-interview.md`), not in chat: one question per repo on the same page, "Push branch `<branch>` to `<remote>`?" with options Push / Not yet (Vietnamese: "Push nhánh … lên …?", Push / Chưa push); the context of each is its own `git log --oneline <base>..HEAD`. On a branch the user's rules forbid pushing (e.g. `master`), the question says so and recommends Not yet.
8. If the user chose Push: when the user's push rules require fetching and merging the target branch first, the orchestrator does that (the only git commands that change file content that cook runs: the fetch + merge, and `git merge --abort` on a conflict); the merge commit uses the same commit identity as § Commit. If the merge refuses to start (uncommitted or staged changes in its way, an untracked file it would overwrite), do not stash or clean, and do not retry on your own: do not push; ask on the interview page with git's message, options `Cleaned up, retry` (run the fetch + merge once more) / `Not yet` (Vietnamese: `Đã dọn xong, thử lại` / `Chưa push`). On a conflict (after `git merge --abort`) ask the same two options. After a merge, dispatch `test-engineer` with the § Step 4 prompt and push only if it is green. If not green, do not push: report "not pushed" in the final report, with the failing tests and whether each also fails on the target branch. Push per the user's push rules. The merge commit is not squashed (item 6 ran before it).

**Output:** `✓ Step 6: Finalized - [N] subagents - sync-back done - [K] commits squashed into 1 (or: not squashed: <reason>) - [pushed | not pushed]`

### Final report

The final report goes in chat, in the user's language. It has the `✓ Step N` lines, the commit list (after the squash: the squashed commit with its body), and:

```markdown
## Claude's calls
| Step | Decided | Why | If wrong, fix by |
|---|---|---|---|
```

The heading, the column names and the "None" line are written in the user's language; the Vietnamese names:

| English | Vietnamese |
|---|---|
| Claude's calls | Claude tự quyết |
| Step / Decided / Why / If wrong, fix by | Bước / Đã quyết / Vì sao / Sai thì sửa gì |
| None | Không có |
| For you to decide | Để bạn quyết |
| Plan gaps | Plan bỏ sót |
| Pre-existing | Lỗi có sẵn |

Sources of the rows:
- Choices the plan made that the design did not (Step 2, only when cook wrote the plan).
- The implementers' `Rulings` lines.
- NEEDS_CONTEXT answers Claude ruled on itself.
- Plan changes made during Step 3 (a split phase).
- The outcome of each `⚠️ CANNOT VERIFY` line (from the Finding check).
- REFUTED / UNCLEAR findings from the Finding check.
- Thrash routing to `debugger`.
- Skipped findings, with the reason.
- Files that were not committed.
- Blocking findings still open after the 3 cycles.
- Accepted pre-existing failing tests.
- Files committed outside their phase's ownership.
- DONE_WITH_CONCERNS concerns that were not fixed.
- Branch and worktree creation (§ Step 3).
- The squash (§ Step 6 item 6): the old HEAD and how to undo it, or why it was skipped.

With no rows, write "None" (Không có).

After `## Claude's calls`, add:

```markdown
## For you to decide
### Plan gaps
- <case, file:line, what happens today>
### Pre-existing
- <issue, file:line>
```

"Plan gaps" lists the reviewer's Plan gaps; "Pre-existing" lists the reviewer's Pre-existing items, Dispatch 3's, 4's and 5's Pre-existing and findings the Finding check REFUTED as "pre-existing". Omit the whole section when both lists are empty, and omit an empty list. Headings are written in the user's language (names above).

## Workflow Summary

Legend: `[R]` = human gate

```
0 → 1A scout → 1B research → 1C Q&A [R per round] → playback card [R] → 1D approaches → 1E design.md → builder check → review page [R, notes per section]
  → 2 (orchestrator writes plan + self-review) → 3 (sub-agent per phase; NEEDS_CONTEXT question [R, only when hard to change]) → 4 (test sub-agent) → 5 (review sized by the diff: 1, 2 or 3 reviewers, plus a `security-reviewer` when the Security trigger matched; `verifier` for the Runtime check when a Live check path changed and the Finding check when there are blocking findings) → 6 (finalize sub-agents; push question [R], with its merge follow-up)
```

Human gates live in Step 1. Steps 2–6 run straight through (exceptions: `../SKILL.md` § Gates, marked `[R]` above).
If a plan path is provided at Step 0, skip Steps 1–2 and start at Step 3.

## Critical Rules

- Never skip steps without explicit user instruction.
- **STEP 1 IS NOT DELEGATED.** The design conversation (1C Q&A, 1D approaches, 1E design review) is run by the orchestrator. 1A's code reading runs in `explore`; sub-agents may assist in 1B, plus the builder check agent in 1E. Never write `spec.md`, never invoke `ck-plan` — Step 2 continues in this run.
- **MANDATORY SUBAGENT DELEGATION:** Steps 3, 4, 5, 6 MUST spawn subagents via the `Agent` tool. DO NOT implement, test, or review directly. Resolve every type through `subagent-patterns.md` § Agent Name Mapping first.
  - Step 3: `executor` / `designer` for frontend (one per phase)
  - Step 4: `test-engineer` (and `debugger` if failures)
  - Step 5: `code-reviewer` sized by the diff (§ Step 5) — small: one reviewer returning Section A, Section B and a Cleanup section; large: two in ONE message — agent 1 returns the dual-section gating report (Section A plan-compliance, non-overridable once CONFIRMED + Section B bugs by severity); agent 2 runs Reuse (first) + Simplification + Efficiency + Altitude and collapses findings that are one change. Cleanup lenses never gate. A `security-reviewer` (Dispatch 4) runs when the Security trigger matched, and a third, bug-only `code-reviewer` (Dispatch 5) when the diff is over 400 lines; both gate on Finding-check-CONFIRMED Critical/High. Re-verify after any fix batch. A `verifier` (opus) runs the Runtime check when a Live check path changed and the Finding check when there are blocking findings.
  - Step 6: `executor` (sync-back), `writer` (docs); the orchestrator commits and pushes
- **ALWAYS** create a task list — use `TaskCreate` one task per phase file (§ Step 3 Task hydration), with priority order and dependencies (or `TodoWrite` if Task tools unavailable). This is never skipped.
- **ALWAYS** keep the task list updated in lock-step, not just at the end:
  - `TaskUpdate` → `in_progress` immediately BEFORE dispatching each phase's sub-agent.
  - `TaskUpdate` → `complete` once its report passes the check and its commit lands, or nothing is left to commit (§ Report check, status and commit) — in the same turn, one phase at a time. Never batch status updates to the end of the run.
  - (Fall back to `TodoWrite` for these updates only if Task tools error — but the update still happens.)
- All step outputs follow format: `✓ Step [N]: [status] - [metrics]`
- **VALIDATION:** The workflow is INCOMPLETE if (a) `Agent` tool calls = 0 for Step 3, Step 4, OR Step 5, OR (b) any phase finished without a matching `TaskUpdate` → `complete`, OR (c) the task list still shows `pending`/`in_progress` items for work that is actually done.
