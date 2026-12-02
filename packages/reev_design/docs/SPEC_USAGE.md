# Usage dashboard

Widgets: ReevUsageDashboard (states), ReevUsageSummary, ReevUsageBarChart,
ReevRecorderMetrics. Kit: lib/src/widgets/reev_usage.dart.

## Layout
- ListView, s4 padding, inside ReevSafeSides + ReevReadableWidth on tablets.
- Order: offline banner (when stale), stat cards, "Daily" bar chart,
  "Recorder" metrics. Section gaps s6, header-to-content s2.
- Stat cards: glass fill, md radius, min width 152, wrap on narrow widths.
  Label caption at foregroundSubtle (2 lines max), value lg w700.
- Chart: accent bars, rounded 3, x2s day labels, animates in with baseD
  (instant under reduced motion). Bars grow from the start edge in RTL.
- Recorder metrics: label base subtle / value monoBase always LTR, 1px
  dividers at colors.border.

## States
- loading: ReevSkeletonRows via ReevStateView. empty: panda ReevEmptyState.
- error: ReevErrorState with Retry. offline: ReevOfflineBanner over content.
- Long Arabic and 2.0x text: stat cards wrap (goldens screen_usage_*).

## Data
- Caller localizes labels and formats values ("$4.21", "87%", "3h 42m").
- ReevUsageDay.value is normalized against the week max; no axis labels.

## l10n
All labels are required params fed from ScreensL10n: empty/error/retry
(usageEmptyTitle/usageErrorTitle/screensRetry), sectionLabels
(usageSectionDaily/usageSectionRecorder), offlineLabel (screensOffline),
stat labels (usageStat*), bar valueLabel per day. "Recorder" = the session
recorder: per-session captured metrics (tokens in/out, cache read/write,
wall time), distinct from the aggregated daily usage.
