# Subagent context policy (overlay65, supersedes overlay61 docs)

`reev_services::subagent_context` (pure) + Store glue in `reev-extensions/src/subagent_runs.rs`.

Policy `{thresholdPct 40, action compact|handoff|off, backstopPct 80, maxDepth}`. `perAgent` is removed
(policySet rejects it). Handoff is opt-in.
- `off`: no threshold action. The backstop still compacts (a run must not overflow). Manual stop/compact/handoff work.
- Per-run override: `host/subagent-runs/thresholdSet {runId, thresholdPct|null}` (user only; WS stamps source=user).
  10..100, floored to 30k tokens of the run's window, held below the backstop. `null` clears.
- `list` embeds `context` per run: usedTokens, maxTokens, usedPct, thresholdPct (effective), thresholdTokens,
  usedPctOfThreshold, overridden, level (ok|warn|critical, computed against the effective threshold),
  handoffsLeft, canHandoff, next.
- Store handoff rejects briefs over 20,000 chars (engine truncates first).
- Page: show usedPctOfThreshold + thresholdPct, not only usedPct. Use session/contextBreakdown for the
  category split; its estimatedTokens is the same number the trigger uses.
