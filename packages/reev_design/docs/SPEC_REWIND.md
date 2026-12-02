# Rewind UI

Widgets: ReevRewindView (states), ReevTurnTimeline, ReevRestoreDryRunList,
ReevRewindConflict. Kit: lib/src/widgets/reev_rewind.dart.

## Layout
- ListView, s4 padding. Order: offline banner, conflict card (when present),
  turn timeline, dry-run file list. s4 between blocks.
- Timeline: 20px status dots on a 2px start rail (mirrors in RTL), rows
  min 44. done = success + check, current = accent with pulse (static under
  reduced motion), upcoming = border color + subtlest text, failed =
  destructive + cross. The selected turn shows an undo icon at the end edge.
- Dry run: checkbox + change badge (A/M/D, success/warning/destructive) +
  mono LTR path (ellipsis middle never; end) + lines label. Row min 44;
  tapping anywhere toggles the checkbox.
- Conflict: warning tint card, paths in mono, "Keep both" (ghost) and
  "Overwrite local" (destructive, compact, 44 hit areas) end-aligned.

## States
- loading skeleton, panda empty ("Nothing to rewind"), error with retry,
  offline banner. Long Arabic turns wrap to 2 lines (golden
  screen_rewind_rtl_ar).

## Rules
- Rewind never commits silently: the dry run and the conflict card are the
  commit surface. Overwrite is always destructive-styled and last in row.

## l10n
Required params from ScreensL10n: empty/error/retry, offlineLabel, turn
statusLabel per turn (rewindTurnDone/Current/Upcoming/Failed), changeLabels
markers (rewindChangeAdded/Modified/Deleted - never Latin letters in Arabic),
conflict title/keep/overwrite, linesLabel (rewindLines). Turn rows and
restore rows expose merged semantics (a11y delta 7).
