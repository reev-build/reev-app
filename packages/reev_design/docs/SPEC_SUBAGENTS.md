# Subagent tree

Widgets: ReevSubagentTreeView (states), ReevSubagentTree. Kit:
lib/src/widgets/reev_subagents.dart.

## Layout
- ListView, s4 padding. One row per agent, min 44, indent s5 per depth on
  the start edge (mirrors in RTL).
- Row: collapse chevron (only with children, ReevDirectionalIcon), 8px
  status dot, name (base, 1 line), live detail (xs, first-strong direction),
  status ReevBadge, cancel close button (queued/running only, 44 hit area).
- Status: queued idle/subtlest, running accent + pulse (static under
  reduced motion) + progress badge, done success, failed destructive,
  canceled warning. Badge text always present: never color alone.
- Collapse hides the whole subtree; chevron points start when collapsed.

## States
- loading skeleton, panda empty, error with retry, offline banner.
- Goldens: screen_subagents_ltr / _rtl_ar / _error.

## Behavior
- onCancel receives the subagent id; the kit never cancels on its own.
- Detail lines ("editing lib/main.dart") keep their own direction.

## l10n
Required params from ScreensL10n: statusLabels (subagentQueued/Running/
Done/Failed/Canceled), cancelLabel (subagentsCancelTooltip), empty/error/
retry, offlineLabel. The collapse chevron is a labelled button with expanded
state (a11y delta 7).
