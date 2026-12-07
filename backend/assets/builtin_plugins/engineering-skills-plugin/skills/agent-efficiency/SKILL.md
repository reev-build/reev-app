---
name: agent-efficiency
description: Token- and turn-efficient habits for coding agents — read less, change less, verify once. Use continuously (always-on) when executing tasks: it reduces context bloat, avoids re-doing work, and ships the same correctness with materially fewer tokens and turns.
---

# Agent Efficiency

## Read less

- Target the read: `grep` for the symbol, then read ±40 lines around the hit. Never read a whole large file when one function is in question; never re-read a file you have in context.
- One targeted search beats three exploratory ones. Batch independent searches in a single turn.
- Directory listings once per task, not per step.

## Change less

- The smallest diff that satisfies the requirement wins. No drive-by refactors, no renaming adjacent code, no "while I'm here" fixes unless asked.
- Prefer editing what exists over adding: a config value over a new constant, a built-in over a new helper, deleting dead code over commenting around it.
- Never add: an interface with one implementation, a factory with one product, options for values that never vary, scaffolding "for later".

## Verify once, properly

- Run the narrowest check that proves the change (the affected test file, the single command) — not the full suite, not a smoke test plus the suite plus a rebuild.
- If a check fails, fix the actual cause; re-run the same check. Two full rebuilds per fix is waste.
- Report results as they are: one honest verification beats three claimed ones.

## Context hygiene (the invisible 30%)

- Don't paste large file contents back into answers; cite `path:line`.
- Don't re-derive facts already established in the conversation; reuse them.
- When a task grows past its original scope, split: finish the requested part, then propose the extension — don't silently expand.
- Keep plans in one place (the todo list), not re-narrated in prose each turn.

## Turn discipline

- Batch independent tool calls; sequence only what has data dependency.
- Make the decision at the first rung that holds: does it need to exist → stdlib → platform feature → existing dependency → one line → minimal code.
- When blocked, state the single missing input — not a menu of possibilities.

## Correctness floor (never trade away)

- Input validation at trust boundaries, error handling that prevents data loss, security checks, accessibility, and anything explicitly requested are never cut for efficiency.
- One runnable check stays behind for non-trivial logic.
