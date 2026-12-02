# Where each string goes (design b9facf4e widgets)

Widgets take injected labels with English defaults. The shell passes these from ScreensL10n.

| Widget / param | Key |
|---|---|
| ReevAutomationList.editLabel (tooltip) | automationsEditTooltip(name) / screensEdit |
| ReevAutomationsView.historyLabel | automationsHistory |
| ReevAutomationsView.emptyTitle / errorTitle | automationsEmptyTitle / automationsErrorTitle |
| ReevRunStatus badge text | automationsRunSuccess / Failed / Running / Skipped |
| ReevRewindConflict.title / keepLabel / overwriteLabel | rewindConflictTitle / rewindConflictKeep / rewindConflictOverwrite |
| ReevRewindView.emptyTitle / errorTitle | rewindEmptyTitle / rewindErrorTitle |
| ReevTurn.title / timeLabel | rewindTurn(n) / caller-formatted time (digits via reev_l10n formatTime) |
| ReevRestoreFile.linesLabel | rewindLines(added, removed) |
| ReevSubagentTree.cancelLabel | subagentsCancelTooltip(name) / screensCancel |
| ReevSubagentStatus badge text | subagentQueued / Running / Done / Failed / Canceled |
| ReevSubagentTreeView.emptyTitle / errorTitle | subagentsEmptyTitle / subagentsErrorTitle |
| ReevUsageDashboard.emptyTitle / errorTitle | usageEmptyTitle / usageErrorTitle |
| ReevUsageDashboard.sectionLabels | (usageSectionDaily, usageSectionSession (Session metrics: per-session tokens in/out, cache, wall time)) |
| ReevUsageDashboard.chartLabel / ReevUsageBarChart.barLabel | usageChartDailyCost |
| ReevUsageStat.label | usageStatTokens / Cost / Sessions / Requests |
| ReevOfflineBanner.label | screensOffline |
| retryLabel on error states | screensRetry |

## Hardcoded English that the shell cannot override today (design lane to fix)
1. reev_automations.dart lines 55-58: run status badge text 'Success/Failed/Running/Skipped' (no param).
2. reev_subagents.dart lines 100-108: status text 'Queued/Running/Done/Failed/Canceled' (no param).
3. reev_rewind.dart ~line 205: change markers 'A' / 'M' / 'D' (no param, and Latin letters in an Arabic UI). Need localized text or icon + semantic label (rewindChangeAdded/Modified/Deleted).
4. retryLabel: 'Retry' hardcoded at reev_rewind.dart:364, reev_automations.dart:256, reev_usage.dart:286, reev_subagents.dart:227.
5. English defaults on public params (title 'Newer local changes', keepLabel, overwriteLabel, historyLabel 'Run history', cancelLabel 'Cancel', sectionLabels ('Daily','Recorder'), emptyTitle/errorTitle fallbacks, OfflineBanner label). Suggest making them required, or defaulting to null and asserting in debug, so an English string cannot ship into Arabic by omission.
6. reev_automations.dart:107 joins '${schedule} - ${next}' with a literal ' - '; use automationsScheduleNext so the order and bidi isolation are right in RTL.
7. Resolved by design: "Recorder" = per-session captured metrics, mapped to usageSectionSession = مقاييس الجلسة.
