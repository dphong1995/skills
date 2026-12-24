---
name: brainstorm-pro
description: Hybrid brainstorm — deep scout (ck-style) + one-question-at-a-time with follow-ups (superpowers-style) + a playback card of what was understood + a spec written straight from the Q&A, self-reviewed, read by a fresh builder-check agent, and approved on a local review page (notes per section). Terminates by invoking the ck-plan skill. Use when designing a new feature where reuse-discovery AND rigorous design both matter.
license: MIT
metadata:
  author: phong
  version: "1.11.1"
  combines: [ck:brainstorm, superpowers:brainstorming]
---

<SUBAGENT-STOP>
If you were dispatched as a subagent to execute a specific task, do not follow this skill:
finish the task you were given and report back.
</SUBAGENT-STOP>

# Brainstorm Pro — Hybrid Skill

What the flow does:

- Deep scout before any question; best-practice research right after it when warranted; brutal honesty and pushback on the premise; terminal at `ck-plan`.
- Interview rounds on a local HTML page that sends the answers back to Claude (copy-and-paste as the fallback): one question, or up to 4 independent ones, per round; multi-choice with a recommendation; mid-stream re-explore when an answer reveals a new direction.
- A playback card before the approaches, a spec self-review (4 checks), a builder check by a fresh agent, a Source column in `## Decisions`, and the user's review gate before the plan.

## Start here

Read `references/design-flow.md` now and run its Phases 1–6 as written. The document is the spec; the next step is Phase 7 below.

**Path:** `{plan-root}/{YYYY-MM-DD}-{kebab-slug}/spec.md`, where `{plan-root}` is the project's existing plan directory (`plans/`, else `ai_docs/`, else `docs/plans/`). Same directory ck-plan will resolve to, so the spec and the plan land together — see ck-plan's SKILL.md § "Plan Directory Resolution".

**NOT** `docs/superpowers/specs/` and **NOT** `.omc/specs/` — keep within the project's plan root for the ck-plan handoff.

```
design-flow.md (Phase 1–6) → Phase 7: ck-plan
```

Terminal state is the `ck-plan` skill — never any other implementation skill.

## Hard Gate

This gate is a **precondition on implementation, not a ban on it.** Once it is satisfied, implementation proceeds automatically via the `ck-plan` → `cook` skill chain without a further permission prompt (see Phase 7).

Do NOT invoke any implementation skill, write any code, scaffold any project, or take any implementation action until you have:
1. Written the design as the spec, in sections, and self-reviewed it
2. Shown the spec on its review page, where every section takes the user's notes
3. The user has approved the written spec (Approve (Duyệt) on the page, or an approving reply in chat)

This applies to EVERY project regardless of perceived simplicity. The design can be brief for simple projects, but you MUST present it and get approval.

---

## Phase 7: Terminal — Invoke ck-plan (which runs on into cook)

**Precondition: Phase 6 passed — the user approved the spec (Approve on its review page, or a reply in
chat).** If you cannot point to that answer, you are not in Phase 7. Go back and ask.

Once the user approves the spec, invoke the `ck-plan` skill in the same turn (`Skill` tool, `skill: "ck-plan"`), with no confirmation prompt:

```
ck-plan reads {absolute plan-root}/{date}-{slug}/spec.md as requirements,
SKIP scout/discovery (already done in this brainstorm),
create phase files in the same plan directory.
```

Do NOT invoke `writing-plans` (where `superpowers:brainstorming` hands off) or any other implementation skill. The ONLY skill invoked after this brainstorm is `ck-plan`.

### The chain does not stop at the plan

`ck-plan` ends by auto-invoking `cook`, which implements the plan through subagents. **That is intended and pre-authorized.** Approving the spec at Phase 6 is the user approving the whole chain: spec → plan → implementation.

After handing off, do not stop at the plan to ask, and do not print `/cook {path}` for the user to run. Only the user's own words in this conversation ("just plan", "don't implement yet", `--plan-only`) stop the chain at the plan.

---

## Tool Usage

- `Skill` to invoke `ck-plan` in Phase 7

## Escalation

- **User says "just code it"** → respect; offer minimal "5-line spec" alternative, ask one final confirmation, then go to `ck-plan`. The builder check and the playback card do not run on this branch.

## Final Checklist

- [ ] Every item of the `design-flow.md` checklist is ticked
- [ ] Terminal: `ck-plan` invoked with spec path + skip scout/discovery instruction
- [ ] No implementation code written *before* Phase 6 approval (after it, `ck-plan` → `cook` implements — do not stop to ask)
- [ ] Did NOT stop at the written plan to ask permission to run cook
- [ ] No other implementation skill invoked

Topic: {{ARGUMENTS}}
