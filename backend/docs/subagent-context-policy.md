# Subagent context policy (overlay61)

Module: `reev_services::subagent_context` (pure, no I/O, 10 unit tests).

Policy: `{thresholdPct: 40, action: "compact"|"handoff", backstopPct: 80}`. Handoff is opt-in.
Validation (`Policy::from_value`, for `host/subagent-runs/policySet`): whole numbers, thresholdPct >= 10,
backstopPct <= 95, threshold < backstop, unknown action rejected. Missing fields keep defaults.

Engine hook: the store's `SubagentRunsPort::report` returns
`subagent_context::report_directive(&policy, payload, handoffs_done, stop_requested, action_pending)`
-> `{directive: none|compact|handoff|stop, reason, contextPct}` (same wire shape as overlay60).
- >= threshold: configured action. >= backstop: always compact (a handoff needs headroom for its brief).
- handoff with 5 handoffs already used degrades to compact with a reason. Depth never blocks a handoff
  (the successor runs at the same depth).
- Stop requested from the page wins over everything. `action_pending` suppresses stacked directives.
  Store must set it from subagent.directive until compact.completed/failed or handoff.
- Window unknown (0) = no automatic action.
Page: `run_context_view` -> `{usedTokens,maxTokens,usedPct,level ok|warn|critical,handoffsLeft,canHandoff,next}`.
`cap_brief` = 20k chars, same as engine MAX_BRIEF_CHARS.
