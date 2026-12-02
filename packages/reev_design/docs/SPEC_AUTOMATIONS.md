# Automations

Widgets: ReevAutomationsView (states), ReevAutomationList,
ReevAutomationRunHistory. Kit: lib/src/widgets/reev_automations.dart.

## Layout
- ListView, s4 padding. Order: offline banner, schedule list, "Run history"
  section (caption header, s2 gap) when runs exist.
- Schedule row (min 44): name (base, 2 lines, subtle when disabled),
  "schedule - next run" caption (xs, 2 lines), last-run ReevBadge, edit
  IconButton (44), ReevSwitch with the name as semantic label. Tapping the
  text area also opens edit.
- History row: status badge, time (base), summary (xs, 2 lines), duration
  (xs, LTR) at the end edge.
- Status badges: success/failed/running/skipped, always with text.

## States
- loading skeleton, panda empty ("No automations yet"), error with retry,
  offline banner. Long Arabic names wrap (golden
  screen_automations_rtl_ar); 2.0x text wraps without clipping
  (screen_automations_2x).

## Data
- Caller localizes scheduleLabel, nextRunLabel, timeLabel and summary.
  onToggle/onEdit receive the automation id; the kit holds no state.

## l10n
Required params from ScreensL10n: runLabels (automationsRunSuccess/Failed/
Running/Skipped), editLabel (automationsEditTooltip), historyLabel
(automationsHistory), empty/error/retry, offlineLabel. The row's second line
is the caller-joined `subtitle` (automationsScheduleNext) - the kit never
joins with a literal separator. Edit is the single icon-button trigger (the
row-tap binding was removed as a duplicate).
