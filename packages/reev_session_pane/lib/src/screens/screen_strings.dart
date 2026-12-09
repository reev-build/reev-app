import 'package:material_ui/material_ui.dart';
import 'package:reev_l10n/gen/app_localizations_ar.dart' show ReevL10nAr;
import 'package:reev_l10n/gen/app_localizations_en.dart' show ReevL10nEn;
import 'package:reev_l10n/reev_l10n.dart' show ReevL10n;

/// English + Arabic strings for the rewind, usage, subagents and automations
/// screens.
///
/// The values used to live in two hand-maintained maps in this file, which is
/// how three of four Arabic chip words drifted from the catalog without any
/// test noticing. Every key now reads the catalog: [t] maps the old key to a
/// getter, so the call sites did not move and the drift is unrepresentable.
///
/// Placeholders are declared String in the ARB on purpose. [t] takes them from
/// its args map and hands over the caller's own formatting - automations.dart
/// passes '$n' to everyN, and an int declaration would route that through
/// number formatting and could change the digits on screen.
class ScreenStrings {
  ScreenStrings(this.lang);
  final String lang;
  bool get ar => lang == 'ar';

  static final ReevL10n _ar = ReevL10nAr();
  static final ReevL10n _en = ReevL10nEn();

  static ScreenStrings of(BuildContext context) =>
      ScreenStrings(Localizations.localeOf(context).languageCode);

  static final Map<String, String Function(ReevL10n r, Map<String, Object> a)>
      _table = <String, String Function(ReevL10n r, Map<String, Object> a)>{
    'retry': (r, _) => r.commonRetry,
    'cancel': (r, _) => r.commonCancel,
    'save': (r, _) => r.commonSave,
    'close': (r, _) => r.commonClose,
    'back': (r, _) => r.commonBack,
    'today': (r, _) => r.taskTimelineToday,
    'tomorrow': (r, _) => r.settingsModelProviderStartPlanMetaTomorrow,
    'yesterday': (r, _) => r.taskTimelineYesterday,
    'success': (r, _) => r.automationsRunSuccess,
    'failed': (r, _) => r.subagentFailed,
    // The row note for a permission prompt that expired with no answer. It says
    // what happened and what it cost, which is what the person needs; it is not
    // the catalog's "No answer provided", which is the phrase for a question the
    // app continued past, and this call did not continue - it did not run.
    'permissionExpired': (r, _) => r.chatPermissionTimeoutNoAnswer,
    'running': (r, _) => r.subagentRunning,
    'skipped': (r, _) => r.automationsRunSkipped,
    'rewindTitle': (r, _) => r.sessionPaneRewindTitle,
    'rewindEmpty': (r, _) => r.rewindEmptyTitle,
    'rewindError': (r, _) => r.rewindErrorTitle,
    'rewindHere': (r, _) => r.sessionPaneRewindHere,
    'rewindSwipeHint': (r, _) => r.sessionPaneRewindSwipeHint,
    'rewindActions': (r, _) => r.sessionPaneRewindActions,
    'actRestoreAll': (r, _) => r.sessionPaneActRestoreAll,
    'actRestoreAllHint': (r, _) => r.sessionPaneActRestoreAllHint,
    'actConversation': (r, _) => r.sessionPaneActConversation,
    'actConversationHint': (r, _) => r.sessionPaneActConversationHint,
    'actCode': (r, _) => r.sessionPaneActCode,
    'actCodeHint': (r, _) => r.sessionPaneActCodeHint,
    'actSummarize': (r, _) => r.sessionPaneActSummarize,
    'actSummarizeHint': (r, _) => r.sessionPaneActSummarizeHint,
    'dryRun': (r, _) => r.sessionPaneDryRun,
    'dryRunNone': (r, _) => r.sessionPaneDryRunNone,
    'dryRunLoading': (r, _) => r.sessionPaneDryRunLoading,
    'conflictTitle': (r, _) => r.rewindConflictTitle,
    'keepBoth': (r, _) => r.rewindConflictKeep,
    'overwriteLocal': (r, _) => r.rewindConflictOverwrite,
    'confirmRewind': (r, _) => r.sessionPaneConfirmRewind,
    'confirmSummarize': (r, _) => r.sessionPaneConfirmSummarize,
    'chooseConflict': (r, _) => r.sessionPaneChooseConflict,
    'turnDone': (r, _) => r.sessionPaneTurnDone,
    'turnCurrent': (r, _) => r.rewindTurnCurrent,
    'turnUpcoming': (r, _) => r.sessionPaneTurnUpcoming,
    'turnFailed': (r, _) => r.rewindTurnFailed,
    'filesSelected': (r, a) => r.sessionPaneFilesSelected('${a['n']}', '${a['total']}'),
    'usageTitle': (r, _) => r.chatToolCallWorkflowRunUsageLabel,
    'usageEmpty': (r, _) => r.usageEmptyTitle,
    'usageError': (r, _) => r.usageErrorTitle,
    'session': (r, _) => r.sessionPaneSession,
    'cost': (r, _) => r.usageStatCost,
    'tokens': (r, _) => r.usageStatTokens,
    'cacheHit': (r, _) => r.sessionPaneCacheHit,
    'input': (r, _) => r.tokenDebugColumnInput,
    'output': (r, _) => r.tokenDebugColumnOutput,
    'models': (r, _) => r.sessionPaneModels,
    'budgets': (r, _) => r.sessionPaneBudgets,
    'budgetOf': (r, a) => r.sessionPaneBudgetOf('${a['spent']}', '${a['limit']}'),
    'overBudget': (r, _) => r.sessionPaneOverBudget,
    'nearBudget': (r, _) => r.sessionPaneNearBudget,
    'mobileData': (r, _) => r.sessionPaneMobileData,
    'wifiOnly': (r, _) => r.sessionPaneWifiOnly,
    'wifiOnlyHint': (r, _) => r.sessionPaneWifiOnlyHint,
    'dataThisMonth': (r, _) => r.sessionPaneDataThisMonth,
    'daily': (r, _) => r.usageChartDailyCost,
    'dailyHeader': (r, _) => r.settingsUsageRange7d,
    'recorder': (r, _) => r.sessionPaneRecorder,
    'share': (r, a) => r.sessionPaneShare('${a['pct']}'),
    'subTitle': (r, _) => r.settingsSubagentsTitle,
    'subEmpty': (r, _) => r.subagentsEmptyTitle,
    'subError': (r, _) => r.sessionPaneSubError,
    'subCancel': (r, _) => r.commonCancel,
    'subSummary': (r, a) => r.sessionPaneSubSummary('${a['running']}', '${a['done']}', '${a['failed']}'),
    'autoTitle': (r, _) => r.settingsAutomationsTitle,
    'autoEmpty': (r, _) => r.automationsEmptyTitle,
    'autoError': (r, _) => r.automationsErrorTitle,
    'tabAutomations': (r, _) => r.settingsAutomationsTitle,
    'tabInbox': (r, _) => r.sessionPaneTabInbox,
    'inboxEmpty': (r, _) => r.sessionPaneInboxEmpty,
    'inboxUnread': (r, a) => r.sessionPaneInboxUnread('${a['n']}'),
    'newAuto': (r, _) => r.sessionPaneNewAuto,
    'templates': (r, _) => r.sessionPaneTemplates,
    'editAuto': (r, _) => r.sessionPaneEditAuto,
    'name': (r, _) => r.formsLabelsName,
    'prompt': (r, _) => r.sessionPanePrompt,
    'schedule': (r, _) => r.automationsFormScheduleLabel,
    'time': (r, _) => r.resourceManagerNetworkTime,
    'budget': (r, _) => r.sessionPaneBudget,
    'deleteAuto': (r, _) => r.sessionPaneDeleteAuto,
    'deleteAutoBody': (r, _) => r.sessionPaneDeleteAutoBody,
    'delete': (r, _) => r.commonDelete,
    'profile': (r, _) => r.sessionPaneProfile,
    'enabled': (r, _) => r.settingsSkillsDetailEnabled,
    'history': (r, _) => r.automationsHistory,
    'edit': (r, _) => r.screensEdit,
    'every': (r, _) => r.automationsFrequencyHourly,
    'daily2': (r, _) => r.usageSectionDaily,
    'weekdays': (r, _) => r.sessionPaneWeekdays,
    'weekly': (r, _) => r.sidebarUsagePlanWeekly,
    'monthly': (r, _) => r.settingsModelProviderCodingPlanPeriodMonthly,
    'custom': (r, _) => r.automationsFrequencyCustom,
    'cronExpr': (r, _) => r.sessionPaneCronExpr,
    'cronInvalid': (r, _) => r.sessionPaneCronInvalid,
    'once': (r, _) => r.sessionPaneOnce,
    'everyN': (r, a) => r.sessionPaneEveryN('${a['n']}'),
    'everyOne': (r, _) => r.sessionPaneEveryOne,
    'everyTwo': (r, _) => r.sessionPaneEveryTwo,
    'paused': (r, _) => r.sessionPanePaused,
    'nextAt': (r, a) => r.sessionPaneNextAt('${a['when']}'),
    'lastAt': (r, a) => r.sessionPaneLastAt('${a['when']}'),
    'neverRun': (r, _) => r.sessionPaneNeverRun,
    'missed': (r, a) => r.sessionPaneMissed('${a['n']}'),
    'missedHint': (r, a) => r.sessionPaneMissedHint('${a['n']}'),
    'approve': (r, _) => r.settingsMcpPinsApprove,
    'deny': (r, _) => r.chatPermissionDeny,
    'approvalNeeded': (r, _) => r.sessionPaneApprovalNeeded,
    'exactCommand': (r, _) => r.sessionPaneExactCommand,
    'exactDiff': (r, _) => r.sessionPaneExactDiff,
    'resultReady': (r, _) => r.chatToolCallResult,
    'runFailed': (r, _) => r.sessionPaneRunFailed,
    'nameRequired': (r, _) => r.formsValidationNameRequired,
    'promptRequired': (r, _) => r.sessionPanePromptRequired,
    'budgetInvalid': (r, _) => r.sessionPaneBudgetInvalid,
    'useTemplate': (r, _) => r.sessionPaneUseTemplate,
    'fromAuto': (r, a) => r.sessionPaneFromAuto('${a['name']}'),
    'sun': (r, _) => r.automationsWeekday0,
    'mon': (r, _) => r.automationsWeekday1,
    'tue': (r, _) => r.automationsWeekday2,
    'wed': (r, _) => r.automationsWeekday3,
    'thu': (r, _) => r.automationsWeekday4,
    'fri': (r, _) => r.automationsWeekday5,
    'sat': (r, _) => r.automationsWeekday6,
    'hourly': (r, _) => r.sessionPaneHourly,
    'at': (r, _) => r.sessionPaneAt,
    'offline': (r, _) => r.screensOffline,
    'chAdded': (r, _) => r.gitKindAdded,
    'chModified': (r, _) => r.gitKindModified,
    'chDeleted': (r, _) => r.gitKindDeleted,
    'stQueued': (r, _) => r.subagentQueued,
    'stRunning': (r, _) => r.subagentRunning,
    'stDone': (r, _) => r.subagentDone,
    'stFailed': (r, _) => r.subagentFailed,
    'stCanceled': (r, _) => r.subagentCanceled,
  };

  /// Every key [t] dispatches, for the call-site guard in
  /// test/screen_strings_dispatch_test.dart.
  static Set<String> get keys => _table.keys.toSet();

  String t(String key, [Map<String, Object> args = const {}]) {
    final f = _table[key];
    if (f == null) return key;
    return f(lang == 'ar' ? _ar : _en, args);
  }

  /// "Today 09:00" / "Tomorrow 09:00" / "Mon 09:00", relative to [now].
  String when(DateTime now, DateTime x) {
    final d0 = DateTime(now.year, now.month, now.day);
    final d1 = DateTime(x.year, x.month, x.day);
    final diff = d1.difference(d0).inDays;
    final hm =
        '${x.hour.toString().padLeft(2, '0')}:${x.minute.toString().padLeft(2, '0')}';
    final day = switch (diff) {
      0 => t('today'),
      1 => t('tomorrow'),
      -1 => t('yesterday'),
      _ => t(const [
          'mon',
          'tue',
          'wed',
          'thu',
          'fri',
          'sat',
          'sun'
        ][x.weekday - 1]),
    };
    return '$day $hm';
  }

  ({String added, String modified, String deleted}) get changeLabels =>
      (added: t('chAdded'), modified: t('chModified'), deleted: t('chDeleted'));
  ({String queued, String running, String done, String failed, String canceled})
      get subStatus => (
            queued: t('stQueued'),
            running: t('stRunning'),
            done: t('stDone'),
            failed: t('stFailed'),
            canceled: t('stCanceled')
          );
  ({String success, String failed, String running, String skipped})
      get runLabels => (
            success: t('success'),
            failed: t('failed'),
            running: t('running'),
            skipped: t('skipped')
          );

  String usd(double v) => '\$${v.toStringAsFixed(2)}';

  String compact(int n) => n >= 1000000
      ? '${(n / 1000000).toStringAsFixed(1)}M'
      : n >= 1000
          ? '${(n / 1000).toStringAsFixed(1)}k'
          : '$n';

  String bytes(int b) => b >= 1 << 30
      ? '${(b / (1 << 30)).toStringAsFixed(1)} GB'
      : '${(b / (1 << 20)).toStringAsFixed(0)} MB';
}
