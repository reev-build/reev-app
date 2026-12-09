import 'package:flutter/widgets.dart';

/// Minimal en/ar strings. The i18n pipeline track will replace this with ARB;
/// keep the getter names stable.
/// ICU plural forms of the workflow timeline's count strings (verbatim from
/// app_en.arb / app_ar.arb; the pane's tf() does no ICU, so plural keys live
/// here as form tables picked by CLDR rules).
const Map<String, Map<String, String>> _pluralsEn = {
  'chatToolCallWorkflowTimelineRounds': {
    'one': 'visited {count} time',
    'other': 'visited {count} times',
  },
  'chatToolCallWorkflowTimelineRosterMoreTitle': {
    'one': '{count} more subagent · list everyone in the run pane',
    'other': '{count} more subagents · list everyone in the run pane',
  },
  'chatToolCallWorkflowTimelineRosterDoorFold': {
    'one': '{count} more subagent · fold',
    'other': '{count} more subagents · fold',
  },
  'chatToolCallWorkflowTimelineRosterDoorList': {
    'one': '{count} more subagent · list them here',
    'other': '{count} more subagents · list them here',
  },
  'chatToolCallWorkflowDigestHoles': {
    'one': '{count} hole to fill',
    'other': '{count} holes to fill',
  },
  'modelTrajectorySummaryCalls': {
    'one': '{count} call',
    'other': '{count} calls',
  },
  'chatPermissionWorkflowMaxConcurrency': {
    'one': 'At most {count} subagent at once',
    'other': 'At most {count} subagents at once',
  },
  'chatToolCallWorkflowCardPhases': {
    'one': '{count} phase',
    'other': '{count} phases',
  },
  'chatToolCallWorkflowDigestQuestions': {
    'one': '{count} question',
    'other': '{count} questions',
  },
  'chatToolCallWorkflowCardHoles': {
    'one': '{count} hole',
    'other': '{count} holes',
  },
  'chatToolCallWorkflowRunArtifactsPresetItems': {
    'one': '{count} item',
    'other': '{count} items',
  },
  'chatToolCallWorkflowFeedbackCount': {
    'one': '{count} note',
    'other': '{count} notes',
  },
};

const Map<String, Map<String, String>> _pluralsAr = {
  'chatToolCallWorkflowFeedbackCount': {
    'zero': '{count} ملاحظة',
    'one': 'ملاحظة واحدة',
    'two': 'ملاحظتان',
    'few': '{count} ملاحظات',
    'many': '{count} ملاحظة',
    'other': '{count} ملاحظة',
  },
  'chatToolCallWorkflowTimelineRounds': {
    'zero': 'تمت زيارته {count} مرة',
    'one': 'تمت زيارته مرة واحدة',
    'two': 'تمت زيارته مرتين',
    'few': 'تمت زيارته {count} مرات',
    'many': 'تمت زيارته {count} مرة',
    'other': 'تمت زيارته {count} مرة',
  },
  'chatToolCallWorkflowTimelineRosterMoreTitle': {
    'zero': '{count} وكيلًا فرعيًا آخر · اعرض الجميع في لوحة التشغيل',
    'one': 'وكيل فرعي آخر · اعرض الجميع في لوحة التشغيل',
    'two': 'وكيلان فرعيان آخران · اعرض الجميع في لوحة التشغيل',
    'few': '{count} وكلاء فرعيين آخرين · اعرض الجميع في لوحة التشغيل',
    'many': '{count} وكيلًا فرعيًا آخر · اعرض الجميع في لوحة التشغيل',
    'other': '{count} وكيلًا فرعيًا آخر · اعرض الجميع في لوحة التشغيل',
  },
  'chatToolCallWorkflowTimelineRosterDoorFold': {
    'zero': '{count} وكيلًا فرعيًا آخر · طيّ',
    'one': 'وكيل فرعي آخر · طيّ',
    'two': 'وكيلان فرعيان آخران · طيّ',
    'few': '{count} وكلاء فرعيين آخرين · طيّ',
    'many': '{count} وكيلًا فرعيًا آخر · طيّ',
    'other': '{count} وكيلًا فرعيًا آخر · طيّ',
  },
  'chatToolCallWorkflowTimelineRosterDoorList': {
    'zero': '{count} وكيلًا فرعيًا آخر · اعرضهم هنا',
    'one': 'وكيل فرعي آخر · اعرضهم هنا',
    'two': 'وكيلان فرعيان آخران · اعرضهم هنا',
    'few': '{count} وكلاء فرعيين آخرين · اعرضهم هنا',
    'many': '{count} وكيلًا فرعيًا آخر · اعرضهم هنا',
    'other': '{count} وكيلًا فرعيًا آخر · اعرضهم هنا',
  },
  'chatToolCallWorkflowCardPhases': {
    'zero': 'لا مراحل',
    'one': 'مرحلة واحدة',
    'two': 'مرحلتان',
    'few': '{count} مراحل',
    'many': '{count} مرحلة',
    'other': '{count} مرحلة',
  },
  'chatToolCallWorkflowCardHoles': {
    'zero': 'لا فجوات',
    'one': 'فجوة واحدة',
    'two': 'فجوتان',
    'few': '{count} فجوات',
    'many': '{count} فجوة',
    'other': '{count} فجوة',
  },
  'chatPermissionWorkflowMaxConcurrency': {
    'zero': '{count} وكيلًا فرعيًا كحد أقصى في الوقت نفسه',
    'one': 'وكيل فرعي واحد كحد أقصى في الوقت نفسه',
    'two': 'وكيلين فرعيين كحد أقصى في الوقت نفسه',
    'few': '{count} وكلاء فرعيين كحد أقصى في الوقت نفسه',
    'many': '{count} وكيلًا فرعيًا كحد أقصى في الوقت نفسه',
    'other': '{count} وكيلًا فرعيًا كحد أقصى في الوقت نفسه',
  },
  'chatToolCallWorkflowDigestHoles': {
    'zero': 'لا فجوات للملء',
    'one': 'فجوة واحدة للملء',
    'two': 'فجوتان للملء',
    'few': '{count} فجوات للملء',
    'many': '{count} فجوة للملء',
    'other': '{count} فجوة للملء',
  },
  'modelTrajectorySummaryCalls': {
    'zero': 'لا استدعاءات',
    'one': 'استدعاء واحد',
    'two': 'استدعاءان',
    'few': '{count} استدعاءات',
    'many': '{count} استدعاءً',
    'other': '{count} استدعاءً',
  },
  'chatToolCallWorkflowDigestQuestions': {
    'zero': 'لا أسئلة',
    'one': 'سؤال واحد',
    'two': 'سؤالان',
    'few': '{count} أسئلة',
    'many': '{count} سؤالًا',
    'other': '{count} سؤالًا',
  },
  'chatToolCallWorkflowRunArtifactsPresetItems': {
    'zero': 'لا عناصر',
    'one': 'عنصر واحد',
    'two': 'عنصران',
    'few': '{count} عناصر',
    'many': '{count} عنصرًا',
    'other': '{count} عنصرًا',
  },
};

/// key-map convention: a dotted message id from the originals
/// ('chat.toolCall.workflow.card.running') is stored in the maps under its
/// camelCase key ('chatToolCallWorkflowCardRunning').
String paneMessageKey(String dottedId) => dottedId.replaceAllMapped(
    RegExp(r'\.([a-zA-Z0-9])'), (m) => m.group(1)!.toUpperCase());

/// The plural form tables, for test/plural_strings_complete_test.dart: a key
/// with a missing Arabic category falls through to whatever the table returns,
/// which is the blank-value defect one function away from the PaneStrings
/// guard.
const Map<String, Map<String, String>> pluralFormsEn = _pluralsEn;
const Map<String, Map<String, String>> pluralFormsAr = _pluralsAr;

class PaneStrings {
  const PaneStrings._(this._m, {this.arabic = false});
  final Map<String, String> _m;

  /// Arabic map selected (picks the six-form CLDR plural tables).
  final bool arabic;
  static const _en = {
    'send': 'Send',
    'stop': 'Stop',
    'hint': 'Ask for follow-up changes',
    'workedFor': 'Worked for {n} s',
    'copy': 'Copy',
    // chat.selections.addToTask / chat.selections.limit.single, same text as
    // the reference catalog (packages/ui/src/i18n/locales/en-US.ts:1650,1660
    // @ REEV archive 2026-12-01 (copy c7735821, 26,141 files)).
    'selectionAddToChat': 'Add to chat',
    'selectionLimitSingle':
        'A selection can contain at most 8,000 characters.',
    // Values from the shipped catalog: chat.message.like / liked / dislike /
    // disliked (app_localizations_en.dart:17244-17253).
    'like': 'Like',
    'liked': 'Liked',
    'dislike': 'Dislike',
    'disliked': 'Disliked',
    'toolRunning': 'running', 'toolDone': 'done',
    'edit': 'Edit',
    'fork': 'Fork',
    'anchor': 'Anchor',
    'retryStronger': 'Retry with stronger model',
    'workspace': 'Workspace',
    'cancel': 'Cancel',
    'sendNow': 'Send now',
    'save': 'Save',
    'moveUp': 'Move up',
    'moveDown': 'Move down',
    'queuePaused': 'Queue paused',
    'a11yResponding': 'Agent is responding',
    'a11yComplete': 'Response complete',
    'a11yFailed': 'Something failed',
    'resume': 'Resume',
    'on': 'On',
    'permission': 'Permission required',
    'awaiting': 'Awaiting approval',
    'confirm': 'Confirm',
    'permHint': 'Use Tab / arrow keys to choose, then press Enter to confirm',
    'permFree': 'Tell the model what to do instead...',
    'newTask': 'New task',
    'newTaskShortcut': 'Ctrl+N',
    'newTab': 'New tab',
    'openAction': 'Open',
    'appPlugins': 'App plugins',
    'viewAllPlugins': 'View all plugins',
    'noAppPlugins': 'No recommended app plugins yet',
    'pluginMarketplace': 'Plugin Marketplace',
    'automations': 'Automations',
    'taskListSection': 'Task list',
    'projectsSection': 'Projects',
    'tasksSection': 'Tasks',
    'noTasksYet': 'No tasks yet',
    'reevAgent': 'Reev Agent',
    'sidebar': 'Sidebar',
    'terminal': 'Terminal',
    'sidePane': 'Side pane',
    'jumpLatest': 'Jump to latest',
    'tasks': 'Tasks',
    'ofDone': '{done} of {total} done',
    'showAll': 'Show all',
    'more': 'More',
    'rename': 'Rename',
    'collapse': 'Collapse',
    'cuaGroupLabel': 'Computer Use',
    'older': 'Load older',
    'retry': 'Retry', 'retrying': 'Retrying {a} of {n}',
    'sending': 'Sending...',
    'genUiTitle': 'Interactive view',
    'genUiLoading': 'Loading…',
    'genUiFailed': 'Unable to load interactive view',
    'genUiOffline': 'Workspace is offline. Reconnect and retry',
    'genUiOfflineBody':
        'This widget needs a script library that is not cached yet. Connect to the internet and retry.',
    'genUiSnapshot': 'Saved preview',
    'genUiExpand': 'Expand',
    'genUiCollapse': 'Collapse',
    'genUiConfirm': 'Interactive view wants to send a message',
    'genUiOpenLink': 'Open link?',
    'genUiOpenLinkGo': 'Open',
    'genUiWaiting': 'Interactive view will appear when generation completes',
    'genUiIncomplete': 'This response did not finish. The interactive view was not loaded.',
    'genUiInvalidDetail': 'Could not resolve this interactive view reference. Ask the agent to regenerate the file and end the reply with ::visualize /absolute/path/file.html (an absolute path is required).',
    'genUiPreviewBadge': 'Preview',
    // ChatErrorBanner (original ChatErrorBanner.tsx; en verbatim from
    // en-source.json, ar from app_localizations_ar.dart where present).
    'errNoModel': 'No model available. Upgrade or set a custom model.',
    'errRemoteNoModel':
        'This remote device has no available model yet. Configure models on this computer first; they will sync to the remote device automatically after you save.',
    'errSetModels': 'Set',
    'errExpandDetails': 'Details',
    'errCollapseDetails': 'Hide details',
    'errCopyFull': 'Copy',
    'errCopyCopied': 'Full error details copied',
    'errCopyFailed': 'Failed to copy error details: {error}',
    'errFeedback': 'Report issue',
    'errFeedbackOpened': 'Feedback opened with the error context attached',
    'errRetry': 'Retry',
    'errDismiss': 'Dismiss error',
    'remoteReconnect': 'Reconnect',
    'errClaudeUnknownCommand':
        'Claude Code does not recognize {command}. Check the command name, or switch to an Agent/skill that supports it and try again.',
    'errClaudeUnknownCommandArgs':
        'Claude Code does not recognize {command} (args: {args}). Check the command name, or switch to an Agent/skill that supports it and try again.',
    'errSuspiciousEmpty':
        'The model returned no content (often caused by an expired token or plan issues). Please send again.',
    'errCode_TASK_OWNED_BY_OTHER_HOST':
        'This task is already running in another connected view.',
    'errCode_STALE_TASK_OWNER_COMMAND':
        'This action belongs to an older run and was ignored.',
    'errCode_NO_ACTIVE_TASK_OWNER':
        'No active task owner is available for this action.',
    'errCode_OWNER_COMMAND_FAILED':
        'The task owner could not complete this action.',
    'errCode_ZCODE_RUNTIME_MODEL_UNAVAILABLE':
        'The current model is no longer available. Select an available model from the current model list to continue.',
    'errCode_ZCODE_BIGMODEL_TEAM_PLAN_MEMBER_REQUIRED':
        'The current model is unavailable. Check whether the current account has been added to the project member list.',
    'errCode_MEDIA_BUDGET_CURRENT_ATTACHMENT_TOO_LARGE':
        'Current attachments are too large for one request. Remove or compress attachments and try again.',
    'errCode_MEDIA_BUDGET_CURRENT_IMAGE_TOO_LARGE':
        'Current image attachments are too large. Remove or compress images and try again.',
    'errCode_MEDIA_BUDGET_CURRENT_VIDEO_TOO_LARGE':
        'Current video attachments are too large. Remove or compress videos and try again.',
    'errBiz1006': 'Your login session has expired. Please sign in again.',
    'errBiz1005':
        "Today's free plan quota has been used up. Upgrade to continue now, or wait for the quota to reset.",
    'errBiz3006':
        'The current model is not included in this plan. Switch to an allowed model and try again.',
    'errBiz3002':
        'You are sending requests too quickly. Please try again later.',
    'errBiz3001':
        'The request parameters are invalid. Check the input and try again.',
    'errBiz3007':
        'The request was rejected by the gateway security check. Please try again later or contact support.',
    'errBiz3008':
        'The system is busy. Please switch models, upgrade your account, or try again later.',
    'errBiz3009':
        'The system is busy. Please switch models, upgrade your account, or try again later.',
    'errBiz3010':
        'The system is busy. Please switch models, upgrade your account, or try again later.',
    'chatToolCallWorkflowCardStarted': 'Workflow started',
    'chatToolCallWorkflowCardRunning': 'Workflow running',
    'chatToolCallWorkflowCardCompleted': 'Workflow completed',
    'chatToolCallWorkflowCardErrored': 'Workflow errored',
    'chatToolCallWorkflowCardStopped': 'Workflow stopped',
    'chatToolCallWorkflowCardEnded': 'Workflow ended',
    'chatToolCallWorkflowCardSuperseded': 'Workflow superseded',
    'chatToolCallWorkflowCardPhase': '{count} phase',
    'chatToolCallWorkflowCardHole': '{count} hole',
    'chatToolCallWorkflowGraphLaneScript': 'Script',
    'chatToolCallWorkflowGraphLaneUnresolved': 'Unresolved',
    'chatToolCallWorkflowGraphLaneAnonymous': 'Anonymous Subagent',
    'chatToolCallWorkflowGraphLaneAnonymousIndexed':
        'Anonymous Subagent {index}',
    'chatToolCallWorkflowGraphPhaseUnphased': 'Ungrouped',
    'chatToolCallWorkflowGraphPhaseWorkflow': 'Workflow',
    'chatToolCallWorkflowRunStatusPending': 'Pending',
    'chatToolCallWorkflowRunStatusRunning': 'Running',
    'chatToolCallWorkflowRunStatusCompleted': 'Completed',
    'chatToolCallWorkflowRunStatusErrored': 'Errored',
    'chatToolCallWorkflowRunStatusStopped': 'Stopped',
    'chatToolCallWorkflowRunResumable': 'resumable',
    'chatToolCallWorkflowRunStopReasonUser': 'by you',
    'chatToolCallWorkflowRunStopReasonModel': 'by the agent',
    'chatToolCallWorkflowRunStopReasonProvider': 'model error',
    'chatToolCallWorkflowRunStopReasonInterrupted': 'process exited',
    'chatToolCallWorkflowRunStopReasonSuperseded': 'superseded',
    'chatToolCallWorkflowOpenRunDetails': 'Open run details',
    'chatToolCallWorkflowFallbackName': 'Workflow script',
    'chatToolCallExpandDetails': 'Expand tool details',
    'chatToolCallCollapseDetails': 'Collapse tool details',
    'chatPermissionWorkflowSettingsReset': 'Back to the proposed value',
    'chatPermissionWorkflowSettingsWas': 'was {value}',
    'chatPermissionWorkflowSettingsLimitLead': 'At most',
    'chatPermissionWorkflowSettingsLimitTrail': 'subagents at once',
    'chatPermissionWorkflowSettingsLimitNone': 'no limit of its own',
    'chatPermissionWorkflowSettingsModelLead': 'Subagents run on',
    'chatPermissionWorkflowSettingsModelLeadDefault':
        'By default, subagents run on',
    'chatPermissionWorkflowSettingsModelNoCatalog':
        'Subagents stay on the session model',
    'chatPermissionWorkflowSettingsModelNoCatalogDefault':
        'By default, subagents stay on the session model',
    'chatPermissionWorkflowSettingsModelNoCatalogReason':
        'this agent has no model catalog',
    'chatToolCallWorkflowRunSettingsLimit': 'Max concurrency',
    'chatToolCallWorkflowRunSettingsLimitDecrease': 'Lower max concurrency',
    'chatToolCallWorkflowRunSettingsLimitIncrease': 'Raise max concurrency',
    'chatToolCallWorkflowRunSettingsLimitDefault': 'default {n}',
    'chatToolCallWorkflowRunSettingsLimitAtDefault': '= default',
    'chatPermissionWorkflowSubagentModel': 'Subagents run on {model}',
    'chatPermissionWorkflowSubagentModelDefault':
        'By default, subagents run on {model}',
    'chatToolCallWorkflowSubagentModelWithLevel': '{model} · thinking {level}',
    'chatToolCallWorkflowSubagentModelTooltip':
        'Subagents run on {model}. The main agent stays on the session model.',
    'chatToolCallWorkflowRunSettingsModelSession': 'session model',
    'chatToolCallWorkflowRunSettingsModelSessionFallback': 'Session model',
    'chatToolCallWorkflowRunSettingsModelUnavailable': 'unavailable',
    'chatToolbarThoughtLevelTooltip': 'Thought level',
    'chatToolbarThoughtLevelPlaceholder': 'Select reasoning level',
    'chatToolbarThoughtLevelValueOff': 'Off',
    'chatToolbarThoughtLevelValueOn': 'On',
    'chatToolbarThoughtLevelValueMinimal': 'Minimal',
    'chatToolbarThoughtLevelValueLow': 'Low',
    'chatToolbarThoughtLevelValueMedium': 'Medium',
    'chatToolbarThoughtLevelValueHigh': 'High',
    'chatToolbarThoughtLevelValueXhigh': 'Extra high',
    'chatToolbarThoughtLevelValueMax': 'Max',
    'chatToolbarThoughtLevelValueUltra': 'Ultra',
    // Workflow artifact surfaces (artifactPresentation.tsx message ids).
    'chatToolCallWorkflowRunArtifactsKindFile': 'File',
    'chatToolCallWorkflowRunArtifactsKindMarkdown': 'Document',
    'chatToolCallWorkflowRunArtifactsKindChart': 'Chart',
    'chatToolCallWorkflowRunArtifactsKindTable': 'Table',
    'chatToolCallWorkflowRunArtifactsKindMetrics': 'Metrics',
    'chatToolCallWorkflowRunArtifactsKindBoard': 'Board',
    'chatToolCallWorkflowRunArtifactsOpen': 'Open artifact',
    'chatToolCallWorkflowRunArtifactsVersion': 'v{version}',
    'chatToolCallWorkflowRunArtifactsVersionTail': 'v{version}',
    'chatBackgroundResultWorkflowArtifactsMore': '+{count}',
    'chatToolCallWorkflowCompletionMoreArtifacts': '{count} more',
    'chatToolCallWorkflowSettingsChangeKind': 'Settings changed',
    'chatToolCallWorkflowSettingsChangeModel': 'subagents on {model}',
    'chatToolCallWorkflowSettingsChangeModelSession':
        'subagents back on the session model',
    'chatToolCallWorkflowSettingsChangeLimit': 'at most {n} at once',
    'chatToolCallWorkflowSettingsChangeLimitDefault':
        'limit back to the default',
    'chatWorkflowLaunchSettingsModel': 'Subagent model',
    'chatWorkflowLaunchSettingsLimit': 'Max concurrency',
    'chatWorkflowLaunchSettingsSessionModel': 'session model',
    'chatWorkflowLaunchSettingsDefaultLimit': 'default',
    'chatWorkflowLaunchSettingsDefaultLimitValue': 'default {n}',
    'chatToolCallWorkflowRunResume': 'Resume run',
    'chatToolCallWorkflowRunCancel': 'Stop run',
    'chatToolCallWorkflowRunCancelling': 'Stopping…',
    'chatToolCallWorkflowRunStopHint':
        'You can resume later; finished steps are kept.',
    'chatToolCallWorkflowRunSettingsTitle': 'Configure workflow',
    'chatToolCallWorkflowRunTruncated':
        'Details shown for {shown} of {total} steps',
    'modelTrajectoryTitle': 'Model trajectory',
    'modelTrajectoryEmpty':
        'No model calls recorded (only Reev Agent writes model-io)',
    // Three different drops set the answer's `truncated` flag, and they drop from
    // opposite ends: the read's limit keeps the newest calls and loses the oldest, the
    // per-turn ceiling stops recording so the newest calls of that turn are the ones
    // missing, and the file roll drops the oldest. This sentence is true of all three on
    // purpose. Do not "fix" it into one that names an end: it would be false for the
    // other two, and the direction is not on the wire to check.
    'modelTrajectoryTruncated':
        'Some calls are missing from this list',
    'modelTrajectoryRecordCut': 'Cut to fit the size limit',
    'modelTrajectorySearchPlaceholder': 'Search trajectory content\u2026',
    'modelTrajectoryRoleSystem': 'System',
    'modelTrajectoryRoleUser': 'User',
    'modelTrajectoryRoleAssistant': 'Assistant',
    'modelTrajectoryRoleTool': 'Tool result',
    'modelTrajectoryReasoning': 'Reasoning',
    'modelTrajectoryToolCall': 'Tool call',
    'modelTrajectoryToolResult': 'Tool result',
    'modelTrajectoryToolInput': 'Input',
    'modelTrajectoryToolOutput': 'Output',
    'modelTrajectoryToolId': 'ID',
    'modelTrajectoryUsageInput': 'in {count}',
    'modelTrajectoryUsageOutput': 'out {count}',
    'modelTrajectorySummaryTokens': 'Total token usage',
    'modelTrajectoryInputSection': 'Input',
    'modelTrajectoryOutputSection': 'Output',
    'modelTrajectorySourceMain': 'Main session',
    'modelTrajectorySourceSubagent': 'Subagent',
    'modelTrajectorySourceCompact': 'Compaction',
    'modelTrajectorySourceSidecar': 'Sidecar',
    'modelTrajectorySourcePromptEnhance': 'Prompt enhance',
    'modelTrajectorySourceSessionTitle': 'Title generation',
    'modelTrajectorySourceTargetCompletion': 'Goal check',
    'modelTrajectorySourceUnknown': 'Unknown source',
    'modelTrajectoryFinishStop': 'Stopped',
    'modelTrajectoryFinishLength': 'Length limit',
    'modelTrajectoryFinishToolCalls': 'Tool call',
    'modelTrajectoryFinishContentFilter': 'Content filtered',
    'chatToolCallWorkflowTimelineRosterMore': '{count} more',
    'chatToolCallWorkflowTimelineRosterDone': '{count} done',
    'chatToolCallWorkflowTimelineRosterRunning': '{count} running',
    'chatToolCallWorkflowTimelineRosterFailed': '{count} failed',
    'chatToolCallWorkflowTimelineRosterPending': '{count} pending',
    'chatToolCallWorkflowGraphStatusDone': 'done',
    'chatToolCallWorkflowGraphStatusRunning': 'running',
    'chatToolCallWorkflowGraphStatusFailed': 'failed',
    'chatToolCallWorkflowGraphStatusPending': 'pending',
    'chatToolCallWorkflowHoleWaiting': 'waiting',
    'chatToolCallWorkflowTimelineOpenAgent': 'Open the transcript of {name}',
    'chatToolCallWorkflowTimelineOpenScript':
        "Open the script's steps at {phase}",
    'chatToolCallWorkflowDigestHole': '{count} hole to fill',
    'chatToolCallWorkflowTimelineLedgeEarlier':
        '{count} earlier phase(s), scrolled out of view',
    'chatToolCallWorkflowTimelineLedgeLater':
        '{count} later phase(s), scrolled out of view',
    'chatToolCallWorkflowTimelineScrollbar': 'Timeline scroll position',
    'chatToolCallWorkflowHoleHeadTitle':
        'Hole \u201c{name}\u201d · filled by the agent · {time}',
    'chatToolCallWorkflowHoleHeadTitleUntimed':
        'Hole \u201c{name}\u201d · filled by the agent',
    'chatToolCallWorkflowSaveScopeLabel': 'Scope',
    'chatToolCallWorkflowSaveScopeProject': 'Project',
    'chatToolCallWorkflowSaveScopeGlobal':
        'Global · visible from every project',
    'chatToolCallWorkflowSaveScopeHidesGlobal':
        'A global workflow with this name will be hidden by this one',
    'chatToolCallWorkflowSaveScopeHiddenByProject':
        'This project already has a workflow with this name, which will hide this one here',
    'workflowsHubLaunchTitle': 'Run {name}',
    'workflowsHubLaunchTarget': 'Run in',
    'workflowsHubLaunchNoLocalProject':
        'Open a local project to run this workflow',
    'workflowsHubLaunchRequired': 'Required',
    'workflowsHubLaunchScopeProject': 'Project',
    'workflowsHubLaunchScopeGlobal': 'Global',
    'workflowsHubLaunchNote': 'Starts right away in a new session in {project}',
    'workflowsHubLaunchCancel': 'Cancel',
    'workflowsHubLaunchSubmit': 'Run',
    'workflowsHubLaunchErrorRequired': 'Required',
    'workflowsHubLaunchErrorInvalidNumber': 'Must be a number',
    'workflowsHubLaunchErrorInvalidJson': 'Not valid JSON',
    'workflowsHubLaunchErrorInvalidName': 'Invalid workflow name',
    'workflowsHubLaunchErrorNotFound': 'This workflow could not be found',
    'workflowsHubLaunchErrorInvalidArgs': 'Some arguments are invalid',
    'workflowsHubLaunchErrorCompileFailed':
        'The workflow script did not compile',
    'workflowsHubLaunchErrorSessionBusy': 'The session is busy; try again',
    'workflowsHubLaunchErrorStartFailed': 'The workflow could not be started',
    'workflowsHubLaunchErrorUnsupported':
        'The current agent does not support running workflows directly',
    'workflowsHubLaunchErrorGeneric': 'The workflow could not be started',
    'chatToolCallWorkflowSaveRunAction': 'Save',
    'chatToolCallWorkflowSaveRunRunAgain': 'Run again',
    'chatToolCallWorkflowSaveRunStarting': 'Starting…',
    'chatToolCallWorkflowSaveRunChip': 'Saved',
    'chatToolCallWorkflowSaveRunChipHint': 'View in the workflow hub',
    'chatToolCallWorkflowSaveRunAnnounceProject': 'Saved to the project',
    'chatToolCallWorkflowSaveRunAnnounceGlobal': 'Saved as a global workflow',
    'chatToolCallWorkflowSaveRunTitle': 'Save workflow',
    'chatToolCallWorkflowSaveRunLead': 'Let Reev refine and save it',
    'chatToolCallWorkflowSaveRunLeadHint':
        'Reev distills a reusable workflow for you, then asks you to confirm.',
    'chatToolCallWorkflowSaveRunLeadSending': 'Handed to Reev…',
    'chatToolCallWorkflowSaveRunLeadUnsupported':
        'This agent cannot save directly.',
    'chatToolCallWorkflowSaveRunOr': 'or save it as is',
    'chatToolCallWorkflowSaveRunName': 'Name',
    'chatToolCallWorkflowSaveRunNamePlaceholder': 'pr-layered-review',
    'chatToolCallWorkflowSaveRunNameHelper':
        'Letters, digits, - _ . ; 64 characters at most',
    'chatToolCallWorkflowSaveRunNameInvalid': 'Only letters, digits and - _ .',
    'chatToolCallWorkflowSaveRunScopeRemoteOnly':
        'A remote project can only save into the project.',
    'chatToolCallWorkflowSaveRunDescription': 'Description',
    'chatToolCallWorkflowSaveRunDescriptionHelper':
        'When-to-use and arguments can be added later in the workflow hub.',
    'chatToolCallWorkflowSaveRunConsequence':
        'Writes {path}; afterwards it runs again by name from Automations › Workflows.',
    'chatToolCallWorkflowSaveRunOverwrite':
        'This project already has a workflow of this name; saving overwrites it. Its run records stay.',
    'chatToolCallWorkflowSaveRunShadowing': '{text}.',
    'chatToolCallWorkflowSaveRunSubmit': 'Save as is',
    'chatToolCallWorkflowSaveRunSubmitOverwrite': 'Overwrite and save as is',
    'chatToolCallWorkflowSaveRunSubmitSaving': 'Saving…',
    'chatToolCallWorkflowSaveRunErrorInvalidName':
        'Only letters, digits and - _ .',
    'chatToolCallWorkflowSaveRunErrorRunNotFound':
        'This run has no record here, so it cannot be saved directly.',
    'chatToolCallWorkflowSaveRunErrorScriptMissing':
        'This run did not keep its script, so use the path above.',
    'chatToolCallWorkflowSaveRunErrorTargetExists':
        'A workflow of this name exists; confirm the overwrite and save again.',
    'chatToolCallWorkflowSaveRunErrorCompileFailed':
        'The script did not pass typecheck; nothing was written.',
    'chatToolCallWorkflowSaveRunErrorWriteError':
        'Writing failed; nothing was saved.',
    'chatToolCallWorkflowSaveRunErrorGeneric': 'Saving failed.',
    'wfSaveTitle': 'Save this workflow to the project?',
    'wfSaveOverwriteTitle': 'Overwrite the existing saved workflow?',
    'wfSaveOverwriteHint':
        'A workflow with this name already exists at this path. Saving replaces the whole file.',
    'wfSavePath': 'Path',
    'wfSaveDescription': 'Description',
    'wfSaveWhenToUse': 'When to use',
    'wfSaveArgs': 'Arguments',
    'wfSaveArgsName': 'Name',
    'wfSaveArgsType': 'Type',
    'wfSaveArgsRequired': 'Required',
    'wfSaveArgsDefault': 'Default',
    'wfSaveArgsRequiredYes': 'Required',
    'wfSaveArgsRequiredNo': 'Optional',
    'wfSaveArgsShowAll': 'Show all {count} arguments',
    'wfSaveArgsShowFewer': 'Show fewer arguments',
    'wfSaveShowMore': 'Show more',
    'wfSaveShowLess': 'Show less',
    'wfShowScript': 'Show full script',
    'wfHideScript': 'Hide full script',
    'wfTcWorkflowFallbackName': 'Workflow script',
    'wfTcWorkflowSaveOverwrite': 'overwrite',
    'wfTcWorkflowSaveScopeLabel': 'Scope',
    'wfTcWorkflowScopeGlobal': 'Global',
    'wfTcWorkflowSaveScopeGlobal': 'Global · visible from every project',
    'wfTcWorkflowSaveScopeProject': 'Project',
    'wfTcWorkflowSaveSaving': 'Saving workflow',
    'wfTcWorkflowSaveSaved': 'Saved workflow',
    'remErrSrcRemoveCallbackMissing':
        'The device cannot be removed because desktop connection cleanup is not ready.',
    'remErrSrcRemoveCallbackFailed':
        'The device cannot be removed because connection cleanup failed. Nothing was deleted.',
    'remErrSrcRemovePersistFailed':
        'The device is disconnected, but local records could not be fully deleted. Try again later.',
    'remErrAuthentication': 'SSH authentication failed',
    'remErrHostUnreachable': 'Unable to connect to host',
    'remErrConnectionTimeout': 'Connection timed out',
    'remErrHostNotFound': 'Host not found',
    'remErrHostKeyChanged': 'Host identity has changed',
    'remErrDownloadFailed': 'Download failed',
    'remErrUploadFailed': 'Upload failed',
    'remErrPreflightFailed': 'Remote environment check failed',
    'remErrInstallFailed': 'Remote installation failed',
    'remErrSpaceInsufficient': 'Not enough space on remote device',
    'remErrPermissionDenied': 'Remote write permission denied',
    'remErrConnectionCanceled': 'Connection canceled',
    'remErrUnknown': 'Connection failed',
    'remErrSourceServerInstallRequired':
        'The remote device is not installed. Confirm installation to continue.',
    'remErrSourceServerIdentityChangePending':
        'The connection target identity has changed. Confirm whether to use it as a new device.',
    'remErrSourceServerUpgradeRequired':
        'remote device is incompatible with this Reev Desktop version and must be upgraded.',
    'remErrSourceServerRunningTasks':
        'remote device still has running tasks. Wait for them to finish or confirm a forced update.',
    'remErrWorkspaceTaskIdentityConflict':
        'This remote directory contains task identity conflicts that cannot be merged automatically.',
    'remErrWorkspaceConfigConflict':
        'This remote directory contains configuration conflicts that cannot be merged automatically.',
    'remErrWorkspaceMigrationPlanDiverged':
        'A new workspace identity appeared while migration was paused. Review the migration report before retrying.',
    'remErrWorkspaceSessionGenerationChanged':
        'The session database changed while migration was paused. Restore the recorded generation before retrying.',
    'remErrBindCanceled': 'The remote workspace attachment was canceled.',
    'remErrRecoveryBudgetExhausted':
        'Automatic recovery stopped after {attempt}/{limit} attempts. Reconnect manually to try again.',
    'remErrBindSessionMissing':
        'The remote workspace session is no longer available. Reconnect and try again.',
    'remErrWorkspaceDirectoryUnavailable':
        'The remote project directory is missing, is not a folder, or cannot be accessed. Check the directory and permissions, then try again.',
    'remErrCredentialsRequired':
        'No usable SSH password or private-key credential is available. Return to settings to add one.',
    'remErrRetryableHint': 'You can try again later.',
    'remSendUnavailable': 'Device disconnected. Sending is unavailable.',
    'remErrHostUnreachableWsl': 'Cannot access WSL distribution',
    'remErrHostUnreachableDocker': 'Cannot access container',
    'remErrConnectionTimeoutWsl': 'WSL connection timed out',
    'remErrConnectionTimeoutDocker': 'Container connection timed out',
    'remErrHostNotFoundWsl': 'Distribution not found',
    'remErrHostNotFoundDocker': 'Container not found',
    'remErrPreflightFailedWsl': 'Distribution environment check failed',
    'remErrPreflightFailedDocker': 'Container environment check failed',
    'remErrInstallFailedWsl': 'Distribution installation failed',
    'remErrInstallFailedDocker': 'Container installation failed',
    'remErrSpaceInsufficientWsl': 'Distribution is out of space',
    'remErrSpaceInsufficientDocker': 'Container is out of space',
    'remErrPermissionDeniedWsl': 'No write permission in distribution',
    'remErrPermissionDeniedDocker': 'No write permission in container',
    'errBiz3102':
        'This run exceeded the maximum single-run time. Create a new off-peak task to continue.',
    'errBiz2007':
        'The upstream service is temporarily unavailable. Please try again later.',
    'errBiz429':
        'You are sending requests too quickly. Please try again later.',
    'errCopyHeading': 'Reev Error Info',
    'errCopySummary': 'Error Summary',
    'errCopyTraceId': 'TraceID: {traceId}',
    'errCopyDetail': 'Error Details',
    // BackgroundTaskElapsedLabel + MessageChangeSummaryPanel.
    'elapsedMinutesSeconds': 'Running for {minutes}m {seconds}s',
    'elapsedSeconds': 'Running for {seconds}s',
    'csFilesOne': '{count} file changed',
    'csFilesOther': '{count} files changed',
    'csReverted': 'Undone',
    'csRewind': 'Undo',
    'csCollapse': 'Collapse changed files',
    'csExpand': 'Expand changed files',
    'csReview': 'Review',
    // Workflow permission surfaces (en verbatim from en-source.json).
    'wfHolesLabel': 'Holes',
    'wfHolesNote': 'The run pauses at a hole until the agent fills it.',
    'wfTitle': 'Run this workflow?',
    'wfAmendTitle': 'Amend this workflow?',
    'wfHoleTitle': 'Fill this hole?',
    'wfAmends': 'Amends run',
    'wfAmendsRunning': 'still running, will be stopped',
    'wfAmendsScriptUnchanged': 'script unchanged',
    'wfMaxConcurrency': 'At most {count} subagents at once',
    'wfSubagentModel': 'Subagents run on {model}',
    'wfSubagentModelDefault': 'By default, subagents run on {model}',
    'wfRefine': 'Refine',
    'wfRefinePlaceholder': 'Describe how the workflow should change…',
    'wfSavedBadge': 'Saved workflow',
    'wfSavedScopeProject': 'project',
    'wfSavedArgs': 'Arguments',
    'wfSaveOverwrite': 'overwrite',
    'wfSaveArgName': 'Name',
    'wfSaveArgType': 'Type',
    'wfSaveArgRequired': 'Required',
    'wfSaveArgDefault': 'Default',
    'wfSaveArgRequiredYes': 'Required',
    'wfSaveArgRequiredNo': 'Optional',
    'wfFallbackName': 'Workflow script',
    'wfSettingsLimitLead': 'At most',
    'wfSettingsLimitNone': 'no limit of its own',
    'wfSettingsLimitTrail': 'subagents at once',
    'wfSettingsModelLead': 'Subagents run on',
    'wfSettingsModelLeadDefault': 'By default, subagents run on',
    'wfSettingsModelNoCatalog': 'Subagents stay on the session model',
    'wfSettingsModelNoCatalogDefault':
        'By default, subagents stay on the session model',
    'wfSettingsModelNoCatalogReason': 'this agent has no model catalog',
    'wfSettingsReset': 'Back to the proposed value',
    'wfSettingsWas': 'was {value}',
    'wfAllowForSession': 'Always allow in this session',
    'wfAllowForSessionAdjusted':
        'This run with the adjusted settings; later runs are not asked and carry their own',
    'wfAllowForSessionDescription':
        'Do not ask again for workflows in this session',
    'wfAllowOnceAdjusted': 'Run once with the adjusted settings',
    // create_workflow result card (en verbatim from en-US.ts unless INFERRED).
    'wfResultCompiled': 'compiled',
    'wfResultToFix': '{count} to fix',
    'wfResultNotRun': 'not run',
    'wfFeedbackTitle': 'Compiler feedback',
    'wfFeedbackLede':
        'Typecheck did not pass, so nothing ran. The feedback went back to the model to revise and resubmit.',
    'wfFeedbackRule': 'rule {code}',
    'wfTruncated': 'Some diagnostics were omitted.',
    'wfGraphTruncated': 'Graph too large — some participants were omitted.',
    // INFERRED: the original never renders a graphless row (no payload, no
    // row); this is the pane's honest empty state for the reference "no site
    // could be analysed" case.
    'wfEmptyGraph': 'No workflow steps could be analysed from this script.',
    // INFERRED: the payload carries no approximate flag; a step with `source`
    // is a may-set expansion copy whose position is inherited from the site it
    // was expanded from, so the card marks it approximate.
    'wfLocApprox':
        'Approximate location: inherited from the site this step was expanded from.',
    'copyDetails': 'Copy details', 'detailsCopied': 'Details copied',
    'offlineMsg': 'You are offline. Messages send when you reconnect.',
    'reconnectingMsg': 'Reconnecting...', 'reconnect': 'Reconnect',
    'mentionEmpty': 'No matches', 'mentionLoading': 'Searching...',
    'mentionError': 'Could not search',
    'mentionPanel': 'Suggestions', 'uploading': 'Uploading',
    'uploadFailed': 'Upload failed. Tap to retry',
    // INFERRED copy: the original locale files were not in the source drop,
    // only the message ids (chat.mention.*, chat.slash.*).
    'mentionSearchHint': 'Type to search plugins, files, or conversations',
    'mentionSessionsSearchHint': 'Type to search sessions',
    'mentionSkillsSearchHint': 'Type to search skills',
    'mentionEmptyResults': 'No matching results',
    'mentionPluginsTitle': 'Plugins',
    'mentionPluginsEmpty': 'No plugins available',
    'mentionFilesTitle': 'Files', 'mentionFilesEmpty': 'No matching files',
    'mentionSessionsTitle': 'Sessions',
    'mentionSessionsEmpty': 'No matching sessions',
    'mentionWhiteboardsTitle': 'Whiteboards',
    'mentionWhiteboardsEmpty': 'No whiteboards yet',
    'mentionSkillsTitle': 'Skills', 'mentionSkillsEmpty': 'No matching skills',
    'mentionPluginsConflict': 'Name conflict; cannot be referenced',
    'slashPanel': 'Commands',
    'slashSearchHint': 'Type to search commands, skills, or agents',
    'slashCommandsTitle': 'Commands',
    'slashCommandsEmpty': 'No matching commands',
    'slashSubagentsTitle': 'Agents',
    'slashSubagentsEmpty': 'No matching agents',
    'attachStrip': 'Attachments',
    // ADD card (en verbatim from the recording; old app had no ar locale,
    // so the ar values below are INFERRED translations).
    'addTitle': 'ADD',
    'addAttachments': 'Attachments',
    'addPlugins': 'PLUGINS',
    'addSessions': 'SESSIONS',
    'addContext': 'Add context',
    'addCapabilities': 'Choose capabilities',
    'addSkills': 'Choose skills',
    'addSearchHint': 'Type to search plugins, files, and chats',
    'modelSheetModels': 'Models',
    'modelSheetEffort': 'Effort',
    'modelSheetManage': 'Manage models',
    'genUiWebLoading': 'Loading interactive view...',
    'genUiWebErrorTitle': 'Could not load the interactive view',
    'genUiWebRetry': 'Retry',
    'genUiWebLibraryMissingTitle': 'Interactive view unavailable offline',
    'genUiWebLibraryMissingBody':
        'Connect to the internet once to download the interactive library for this artifact.',
    'genUiWebSnapshot': 'Preview snapshot', 'genUiWebExpand': 'Expand',
    'genUiWebCollapse': 'Collapse',
    'attach': 'Add file',
    'removeChip': 'Remove',
    'default': 'Ask before changes',
    'guarded': 'Autonomous mode',
    'plan': 'Plan mode',
    'twop': '2P Mode',
    'dDefault': 'Ask before file changes.',
    'dGuarded': 'Ask when there\'s risk',
    'dPlan': 'Plan before editing.',
    'dTwop': 'Analyze a remote database (read-only) with SQL tools.',
    'dYolo': 'Run with fewer confirmations.',
    'yolo': 'Full access',
    'yoloConfirmTitle': 'Turn on full access?',
    'yoloConfirmBody':
        'Every change then runs without asking first: file edits, shell commands and network access.',
    'yoloConfirmAck': 'I understand the app will not ask me again',
    'yoloConfirmCta': 'Turn on full access',
    'mode': 'Approval mode',
    'connecting': 'Connecting...',
    'readOnly': 'Read-only session',
    'empty': 'Start a conversation',
    'turnNavLabel': 'Conversation query map',
    'turnNavJumpToQuery': 'Jump to query {index}',
    'turnNavEmptyAssistant': 'No assistant text yet',
    'turnNavRunningAssistant': 'Assistant is still working',
    'turnNavUserFallback': 'User query',
    'reasoning': 'Reasoning',
    // pending approval (Main): Thought row strings, en+ar
    'thought': 'Thought',
    'thoughtFewSeconds': 'a few seconds',
    'thoughtSeconds': '{n} seconds',
    'thoughtOneSecond': '1 second',
    'thinking': 'Thinking',
    'tool': 'Tool',
    'failed': 'Failed to send',
    'dismiss': 'Dismiss',
    'hooksPending':
        '{count} workspace hook(s) pending review; disabled for this session',
    'reviewHooks': 'Review',
    'workingFor': 'Working for {n} s',
    'working': 'Working',
    'tool1': '1 tool',
    'toolN': '{n} tools',
    'interrupted': 'Interrupted',
    'subagentFinished': 'Finished',
    'notRecommended': 'Not recommended',
    'riskLow': 'Low risk',
    'riskMedium': 'Medium risk',
    'riskHigh': 'High risk',
    'recommended': 'Recommended',
    'question': 'Question',
    'questionOf': '{i} of {n}',
    'skip': 'Skip',
    // chat.elicitation.dismiss from the shipped catalog
    // (app_localizations_en.dart:21235). Distinct from 'dismiss' above, which
    // is a banner's "hide".
    'questionDismiss': 'Dismiss',
    // chat.elicitation.countdownSeconds (app_localizations_en.dart:21279): the
    // seconds left before the engine answers an AskUserQuestion by itself.
    'chatElicitationCountdownSeconds': '{seconds}s',
    'expandQuestion': 'Expand question',
    'collapseQuestion': 'Collapse question',
    // chat.interactionOrigin.subagent(.named) from the shipped catalog
    // (app_localizations_en.dart:21182, :21187).
    'originSubagent': 'Subagent',
    'originSubagentNamed': 'Subagent · {description}',
    'back': 'Back',
    'next': 'Next',
    'submit': 'Submit',
    'multiHint': 'Select all that apply',
    'singleHint': 'Choose one',
    'other': 'Other...',
    'otherHint': 'Type your answer...',
    'careful': 'Careful',
    'normal': 'Ask before changes',
    'auto': 'Auto',
  };
  static const _ar = {
    'send': 'إرسال',
    'stop': 'إيقاف',
    'hint': 'اطلب تعديلات إضافية',
    'workedFor': 'عمل لمدة {n} ث',
    'copy': 'نسخ',
    'selectionAddToChat': 'إضافة إلى المحادثة',
    'selectionLimitSingle': 'لا يمكن أن يتجاوز التحديد 8,000 حرف.',
    // Values from the shipped catalog (app_localizations_ar.dart:17222-17231).
    'like': 'إعجاب',
    'liked': 'تم الإعجاب',
    'dislike': 'عدم إعجاب',
    'disliked': 'تم عدم الإعجاب',
    'toolRunning': 'قيد التشغيل', 'toolDone': 'مكتملة',
    'edit': 'تعديل',
    'fork': 'تفرّع',
    'anchor': 'تثبيت',
    'retryStronger': 'أعد المحاولة بنموذج أقوى',
    'workspace': 'مساحة العمل',
    'cancel': 'إلغاء',
    'sendNow': 'أرسل الآن',
    'save': 'حفظ',
    'moveUp': 'تحريك لأعلى',
    'moveDown': 'تحريك لأسفل',
    'queuePaused': 'القائمة متوقفة مؤقتاً',
    'a11yResponding': 'الوكيل يرد الآن',
    'a11yComplete': 'اكتمل الرد',
    'a11yFailed': 'حدث خطأ',
    'resume': 'استئناف',
    'on': 'مفعّل',
    'permission': 'مطلوب إذن',
    'awaiting': 'بانتظار الموافقة',
    'confirm': 'تأكيد',
    'permHint': 'استخدم Tab أو الأسهم للاختيار ثم Enter للتأكيد',
    'permFree': 'أخبر النموذج بما يفعله بدلاً من ذلك...',
    'newTask': 'مهمة جديدة',
    'newTaskShortcut': 'Ctrl+N',
    'newTab': 'علامة تبويب جديدة',
    'openAction': 'فتح',
    'appPlugins': 'إضافات التطبيق',
    'viewAllPlugins': 'عرض كل الإضافات',
    'noAppPlugins': 'لا توجد إضافات مقترحة بعد',
    'pluginMarketplace': 'سوق الإضافات',
    'automations': 'الأتمتة',
    'taskListSection': 'قائمة المهام',
    'projectsSection': 'المشاريع',
    'tasksSection': 'المهام',
    'noTasksYet': 'لا توجد مهام بعد',
    'reevAgent': 'Reev Agent',
    'sidebar': 'الشريط الجانبي',
    'terminal': 'الطرفية',
    'sidePane': 'اللوحة الجانبية',
    'jumpLatest': 'الانتقال إلى الأحدث',
    'tasks': 'المهام',
    'ofDone': 'تم {done} من {total}',
    'showAll': 'عرض الكل',
    'more': 'المزيد',
    'rename': 'إعادة التسمية',
    'collapse': 'طيّ',
    'cuaGroupLabel': 'استخدام الحاسوب',
    'older': 'تحميل الأقدم',
    'retry': 'إعادة المحاولة', 'retrying': 'إعادة المحاولة {a} من {n}',
    'sending': 'جارٍ الإرسال...',
    'genUiTitle': 'عرض تفاعلي',
    'genUiLoading': 'جارٍ التحميل…',
    'genUiFailed': 'تعذّر تحميل العرض التفاعلي',
    'genUiOffline': 'مساحة العمل غير متصلة. أعد الاتصال وحاول مرة أخرى',
    'genUiOfflineBody':
        'تحتاج هذه الأداة إلى مكتبة نصية غير مخزنة بعد. اتصل بالإنترنت وأعد المحاولة.',
    'genUiSnapshot': 'معاينة محفوظة',
    'genUiExpand': 'توسيع',
    'genUiCollapse': 'طيّ',
    'genUiConfirm': 'يريد العرض التفاعلي إرسال رسالة',
    'genUiOpenLink': 'فتح الرابط؟',
    'genUiOpenLinkGo': 'فتح',
    'genUiWaiting': 'سيظهر العرض التفاعلي عند اكتمال التوليد',
    'genUiIncomplete': 'لم يكتمل هذا الرد. لم يُحمَّل العرض التفاعلي.',
    'genUiInvalidDetail': 'تعذّر تحليل مرجع هذا العرض التفاعلي. اطلب من الوكيل إعادة توليد الملف وإنهاء الرد بـ ::visualize /absolute/path/file.html (المسار المطلق مطلوب).',
    'genUiPreviewBadge': 'معاينة',
    'errNoModel': 'لا يوجد نموذج متاح. قم بالترقية أو اضبط نموذجًا مخصصًا.',
    'errRemoteNoModel':
        'لا يتوفر نموذج على هذا الجهاز البعيد بعد. اضبط النماذج على هذا الكمبيوتر أولًا؛ ستتزامن مع الجهاز البعيد تلقائيًا بعد الحفظ.',
    'errSetModels': 'ضبط',
    'errExpandDetails': 'التفاصيل',
    'errCollapseDetails': 'إخفاء التفاصيل',
    'errCopyFull': 'نسخ',
    'errCopyCopied': 'تم نسخ تفاصيل الخطأ كاملة',
    'errCopyFailed': 'فشل نسخ تفاصيل الخطأ: {error}',
    'errFeedback': 'الإبلاغ عن مشكلة',
    'errFeedbackOpened': 'فُتحت الملاحظات مع إرفاق سياق الخطأ',
    'errRetry': 'إعادة المحاولة',
    'errDismiss': 'إغلاق الخطأ',
    'remoteReconnect': 'إعادة الاتصال',
    'errClaudeUnknownCommand':
        'لا يتعرف Claude Code على \u2068{command}\u2069. تحقق من اسم الأمر، أو بدّل إلى وكيل/مهارة تدعمه وحاول مرة أخرى.',
    'errClaudeUnknownCommandArgs':
        'لا يتعرف Claude Code على \u2068{command}\u2069 (الوسائط: \u2068{args}\u2069). تحقق من اسم الأمر، أو بدّل إلى وكيل/مهارة تدعمه وحاول مرة أخرى.',
    'errSuspiciousEmpty':
        'لم يُرجع النموذج أي محتوى (غالبًا بسبب انتهاء صلاحية الرمز أو مشاكل في الخطة). أرسل مرة أخرى.',
    'errCode_TASK_OWNED_BY_OTHER_HOST':
        'هذه المهمة قيد التشغيل بالفعل في عرض آخر متصل.',
    'errCode_STALE_TASK_OWNER_COMMAND':
        'هذا الإجراء ينتمي إلى تشغيل أقدم وتم تجاهله.',
    'errCode_NO_ACTIVE_TASK_OWNER': 'لا يوجد مالك مهمة نشط لهذا الإجراء.',
    'errCode_OWNER_COMMAND_FAILED': 'تعذر على مالك المهمة إكمال هذا الإجراء.',
    'errCode_ZCODE_RUNTIME_MODEL_UNAVAILABLE':
        'النموذج الحالي لم يعد متاحًا. اختر نموذجًا متاحًا من قائمة النماذج الحالية للمتابعة.',
    'errCode_ZCODE_BIGMODEL_TEAM_PLAN_MEMBER_REQUIRED':
        'النموذج الحالي غير متاح. تحقق مما إذا كان الحساب الحالي قد أُضيف إلى قائمة أعضاء المشروع.',
    'errCode_MEDIA_BUDGET_CURRENT_ATTACHMENT_TOO_LARGE':
        'المرفقات الحالية كبيرة جدًا لطلب واحد. احذف بعض المرفقات أو اضغطها وحاول مرة أخرى.',
    'errCode_MEDIA_BUDGET_CURRENT_IMAGE_TOO_LARGE':
        'مرفقات الصور الحالية كبيرة جدًا. احذف بعض الصور أو اضغطها وحاول مرة أخرى.',
    'errCode_MEDIA_BUDGET_CURRENT_VIDEO_TOO_LARGE':
        'مرفقات الفيديو الحالية كبيرة جدًا. احذف بعض الفيديوهات أو اضغطها وحاول مرة أخرى.',
    'errBiz1006': 'انتهت صلاحية جلسة تسجيل الدخول. سجّل الدخول مرة أخرى.',
    'errBiz1005':
        'نفدت حصة الخطة المجانية لهذا اليوم. قم بالترقية للمتابعة الآن، أو انتظر إعادة تعيين الحصة.',
    'errBiz3006':
        'النموذج الحالي غير مشمول في هذه الخطة. بدّل إلى نموذج مسموح وحاول مرة أخرى.',
    'errBiz3002': 'ترسل الطلبات بسرعة كبيرة. حاول مرة أخرى لاحقًا.',
    'errBiz3001': 'معاملات الطلب غير صالحة. تحقق من المدخلات وحاول مرة أخرى.',
    'errBiz3007':
        'رفض فحص أمان البوابة الطلب. حاول مرة أخرى لاحقًا أو اتصل بالدعم.',
    'errBiz3008':
        'النظام مشغول. بدّل النموذج، أو قم بترقية حسابك، أو حاول مرة أخرى لاحقًا.',
    'errBiz3009':
        'النظام مشغول. بدّل النموذج، أو قم بترقية حسابك، أو حاول مرة أخرى لاحقًا.',
    'errBiz3010':
        'النظام مشغول. بدّل النموذج، أو قم بترقية حسابك، أو حاول مرة أخرى لاحقًا.',
    'chatToolCallWorkflowCardStarted': 'بدأ مسار العمل',
    'chatToolCallWorkflowCardRunning': 'مسار العمل قيد التشغيل',
    'chatToolCallWorkflowCardCompleted': 'اكتمل مسار العمل',
    'chatToolCallWorkflowCardErrored': 'حدث خطأ في مسار العمل',
    'chatToolCallWorkflowCardStopped': 'توقف مسار العمل',
    'chatToolCallWorkflowCardEnded': 'انتهى مسار العمل',
    'chatToolCallWorkflowCardSuperseded': 'حلّ محله مسار عمل آخر',
    'chatToolCallWorkflowCardPhase': '{count} مرحلة',
    'chatToolCallWorkflowCardHole': '{count} فجوة',
    'chatToolCallWorkflowGraphLaneScript': 'السكربت',
    'chatToolCallWorkflowGraphLaneUnresolved': 'غير محسوم',
    'chatToolCallWorkflowGraphLaneAnonymous': 'وكيل فرعي مجهول',
    'chatToolCallWorkflowGraphLaneAnonymousIndexed':
        'وكيل فرعي مجهول \u2068{index}\u2069',
    'chatToolCallWorkflowGraphPhaseUnphased': 'غير مجمّع',
    'chatToolCallWorkflowGraphPhaseWorkflow': 'مسار العمل',
    'chatToolCallWorkflowRunStatusPending': 'معلّق',
    'chatToolCallWorkflowRunStatusRunning': 'قيد التشغيل',
    'chatToolCallWorkflowRunStatusCompleted': 'مكتمل',
    'chatToolCallWorkflowRunStatusErrored': 'خطأ',
    'chatToolCallWorkflowRunStatusStopped': 'متوقف',
    'chatToolCallWorkflowRunResumable': 'قابل للاستئناف',
    'chatToolCallWorkflowRunStopReasonUser': 'بواسطتك',
    'chatToolCallWorkflowRunStopReasonModel': 'بواسطة الوكيل',
    'chatToolCallWorkflowRunStopReasonProvider': 'خطأ في النموذج',
    'chatToolCallWorkflowRunStopReasonInterrupted': 'انتهت العملية',
    'chatToolCallWorkflowRunStopReasonSuperseded': 'حلّ محله تشغيل آخر',
    'chatToolCallWorkflowOpenRunDetails': 'فتح تفاصيل التشغيل',
    'chatToolCallWorkflowFallbackName': 'سكربت مسار العمل',
    'chatToolCallExpandDetails': 'توسيع تفاصيل الأداة',
    'chatToolCallCollapseDetails': 'طيّ تفاصيل الأداة',
    'chatPermissionWorkflowSettingsReset': 'العودة إلى القيمة المقترحة',
    'chatPermissionWorkflowSettingsWas': 'كان \u2068{value}\u2069',
    'chatPermissionWorkflowSettingsLimitLead': 'بحد أقصى',
    'chatPermissionWorkflowSettingsLimitTrail': 'وكلاء فرعيين في الوقت نفسه',
    'chatPermissionWorkflowSettingsLimitNone': 'لا حد خاصًا به',
    'chatPermissionWorkflowSettingsModelLead': 'يعمل الوكلاء الفرعيون على',
    'chatPermissionWorkflowSettingsModelLeadDefault':
        'افتراضيًا يعمل الوكلاء الفرعيون على',
    'chatPermissionWorkflowSettingsModelNoCatalog':
        'يبقى الوكلاء الفرعيون على نموذج الجلسة',
    'chatPermissionWorkflowSettingsModelNoCatalogDefault':
        'افتراضيًا يبقى الوكلاء الفرعيون على نموذج الجلسة',
    'chatPermissionWorkflowSettingsModelNoCatalogReason':
        'ليس لهذا الوكيل فهرس نماذج',
    'chatToolCallWorkflowRunSettingsLimit': 'أقصى تزامن',
    'chatToolCallWorkflowRunSettingsLimitDecrease': 'خفض أقصى تزامن',
    'chatToolCallWorkflowRunSettingsLimitIncrease': 'رفع أقصى تزامن',
    'chatToolCallWorkflowRunSettingsLimitDefault': 'الافتراضي \u2068{n}\u2069',
    'chatToolCallWorkflowRunSettingsLimitAtDefault': '= الافتراضي',
    'chatPermissionWorkflowSubagentModel':
        'يعمل الوكلاء الفرعيون على \u2068{model}\u2069',
    'chatPermissionWorkflowSubagentModelDefault':
        'افتراضيًا يعمل الوكلاء الفرعيون على \u2068{model}\u2069',
    'chatToolCallWorkflowSubagentModelWithLevel':
        '\u2068{model}\u2069 · التفكير \u2068{level}\u2069',
    'chatToolCallWorkflowSubagentModelTooltip':
        'يعمل الوكلاء الفرعيون على \u2068{model}\u2069. يبقى الوكيل الرئيسي على نموذج الجلسة.',
    'chatToolCallWorkflowRunSettingsModelSession': 'نموذج الجلسة',
    'chatToolCallWorkflowRunSettingsModelSessionFallback': 'نموذج الجلسة',
    'chatToolCallWorkflowRunSettingsModelUnavailable': 'غير متاح',
    'chatToolbarThoughtLevelTooltip': 'مستوى التفكير',
    'chatToolbarThoughtLevelPlaceholder': 'اختر مستوى الاستدلال',
    // Workflow artifact surfaces (en-US.ts wording; zcode ships no Arabic).
    'chatToolCallWorkflowRunArtifactsKindFile': 'ملف',
    'chatToolCallWorkflowRunArtifactsKindMarkdown': 'مستند',
    'chatToolCallWorkflowRunArtifactsKindChart': 'مخطط',
    'chatToolCallWorkflowRunArtifactsKindTable': 'جدول',
    'chatToolCallWorkflowRunArtifactsKindMetrics': 'مقاييس',
    'chatToolCallWorkflowRunArtifactsKindBoard': 'لوحة',
    'chatToolCallWorkflowRunArtifactsOpen': 'فتح الناتج',
    'chatToolCallWorkflowRunArtifactsVersion': 'v\u2068{version}\u2069',
    'chatToolCallWorkflowRunArtifactsVersionTail': 'v\u2068{version}\u2069',
    'chatBackgroundResultWorkflowArtifactsMore': '+{count}',
    'chatToolCallWorkflowCompletionMoreArtifacts': '{count} أخرى',
    'chatToolCallWorkflowSettingsChangeKind': 'تغيّرت الإعدادات',
    'chatToolCallWorkflowSettingsChangeModel': 'الوكلاء الفرعيون على \u2068{model}\u2069',
    'chatToolCallWorkflowSettingsChangeModelSession':
        'عاد الوكلاء الفرعيون إلى نموذج الجلسة',
    'chatToolCallWorkflowSettingsChangeLimit': '\u2068{n}\u2069 كحد أقصى في الوقت نفسه',
    'chatToolCallWorkflowSettingsChangeLimitDefault': 'عاد الحد إلى الافتراضي',
    'chatWorkflowLaunchSettingsModel': 'نموذج الوكيل الفرعي',
    'chatWorkflowLaunchSettingsLimit': 'أقصى تزامن',
    'chatWorkflowLaunchSettingsSessionModel': 'نموذج الجلسة',
    'chatWorkflowLaunchSettingsDefaultLimit': 'افتراضي',
    'chatWorkflowLaunchSettingsDefaultLimitValue': 'الافتراضي \u2068{n}\u2069',
    'chatToolCallWorkflowRunResume': 'استئناف التشغيل',
    'chatToolCallWorkflowRunCancel': 'إيقاف التشغيل',
    'chatToolCallWorkflowRunCancelling': 'جارٍ الإيقاف…',
    'chatToolCallWorkflowRunStopHint':
        'يمكنك الاستئناف لاحقًا؛ تُحفظ الخطوات المنتهية.',
    'chatToolCallWorkflowRunSettingsTitle': 'إعداد مسار العمل',
    'chatToolCallWorkflowRunTruncated':
        'تُعرض التفاصيل لـ {shown} من {total} خطوة',
    'chatToolbarThoughtLevelValueOff': 'متوقف',
    'chatToolbarThoughtLevelValueOn': 'مفعّل',
    'chatToolbarThoughtLevelValueMinimal': 'أدنى',
    'chatToolbarThoughtLevelValueLow': 'منخفض',
    'chatToolbarThoughtLevelValueMedium': 'متوسط',
    'chatToolbarThoughtLevelValueHigh': 'مرتفع',
    'chatToolbarThoughtLevelValueXhigh': 'مرتفع جدًا',
    'chatToolbarThoughtLevelValueMax': 'أقصى',
    'chatToolbarThoughtLevelValueUltra': 'فائق',
    'modelTrajectoryTitle': 'مسار النموذج',
    'modelTrajectoryEmpty':
        'لا استدعاءات نماذج مسجلة (وكيل Reev وحده يكتب model-io)',
    // Same sentence, same reason: see the note above the English entry.
    'modelTrajectoryTruncated':
        'بعض الاستدعاءات غير موجودة في هذه القائمة',
    'modelTrajectoryRecordCut': 'مقتطع لحد الحجم',
    'modelTrajectorySearchPlaceholder': 'ابحث في محتوى المسار\u2026',
    'modelTrajectoryRoleSystem': 'النظام',
    'modelTrajectoryRoleUser': 'المستخدم',
    'modelTrajectoryRoleAssistant': 'المساعد',
    'modelTrajectoryRoleTool': 'نتيجة الأداة',
    'modelTrajectoryReasoning': 'الاستدلال',
    'modelTrajectoryToolCall': 'استدعاء أداة',
    'modelTrajectoryToolResult': 'نتيجة الأداة',
    'modelTrajectoryToolInput': 'المدخلات',
    'modelTrajectoryToolOutput': 'المخرجات',
    'modelTrajectoryToolId': 'المعرّف',
    'modelTrajectoryUsageInput': 'دخل {count}',
    'modelTrajectoryUsageOutput': 'خرج {count}',
    'modelTrajectorySummaryTokens': 'إجمالي استخدام الرموز',
    'modelTrajectoryInputSection': 'المدخلات',
    'modelTrajectoryOutputSection': 'المخرجات',
    'modelTrajectorySourceMain': 'الجلسة الرئيسية',
    'modelTrajectorySourceSubagent': 'وكيل فرعي',
    'modelTrajectorySourceCompact': 'الضغط',
    'modelTrajectorySourceSidecar': 'المساعد الجانبي',
    'modelTrajectorySourcePromptEnhance': 'تحسين التعليمات',
    'modelTrajectorySourceSessionTitle': 'توليد العنوان',
    'modelTrajectorySourceTargetCompletion': 'فحص الهدف',
    'modelTrajectorySourceUnknown': 'مصدر غير معروف',
    'modelTrajectoryFinishStop': 'توقف',
    'modelTrajectoryFinishLength': 'حد الطول',
    'modelTrajectoryFinishToolCalls': 'استدعاء أداة',
    'modelTrajectoryFinishContentFilter': 'رُشِّح المحتوى',
    'chatToolCallWorkflowTimelineRosterMore': '{count} أخرى',
    'chatToolCallWorkflowTimelineRosterDone': '{count} منتهية',
    'chatToolCallWorkflowTimelineRosterRunning': '{count} قيد التشغيل',
    'chatToolCallWorkflowTimelineRosterFailed': '{count} فاشلة',
    'chatToolCallWorkflowTimelineRosterPending': '{count} معلّقة',
    'chatToolCallWorkflowGraphStatusDone': 'تم',
    'chatToolCallWorkflowGraphStatusRunning': 'قيد التشغيل',
    'chatToolCallWorkflowGraphStatusFailed': 'فشل',
    'chatToolCallWorkflowGraphStatusPending': 'معلّق',
    'chatToolCallWorkflowHoleWaiting': 'بانتظار',
    'chatToolCallWorkflowTimelineOpenAgent': 'فتح نص محادثة \u2068{name}\u2069',
    'chatToolCallWorkflowTimelineOpenScript':
        'فتح خطوات السكربت عند \u2068{phase}\u2069',
    'chatToolCallWorkflowDigestHole': '{count} فجوة للملء',
    'chatToolCallWorkflowTimelineLedgeEarlier':
        '{count} مرحلة سابقة، خارج نطاق الرؤية',
    'chatToolCallWorkflowTimelineLedgeLater':
        '{count} مرحلة لاحقة، خارج نطاق الرؤية',
    'chatToolCallWorkflowTimelineScrollbar': 'موضع تمرير الخط الزمني',
    'chatToolCallWorkflowHoleHeadTitle':
        'الفجوة «\u2068{name}\u2069» · يملؤها الوكيل · \u2068{time}\u2069',
    'chatToolCallWorkflowHoleHeadTitleUntimed':
        'الفجوة «\u2068{name}\u2069» · يملؤها الوكيل',
    'chatToolCallWorkflowSaveScopeLabel': 'النطاق',
    'chatToolCallWorkflowSaveScopeProject': 'المشروع',
    'chatToolCallWorkflowSaveScopeGlobal': 'عام · مرئي من كل مشروع',
    'chatToolCallWorkflowSaveScopeHidesGlobal':
        'سيُخفي هذا المسار مسار عمل عامًا يحمل الاسم نفسه',
    'chatToolCallWorkflowSaveScopeHiddenByProject':
        'لدى هذا المشروع مسار عمل بالاسم نفسه، وسيُخفي هذا هنا',
    'workflowsHubLaunchTitle': 'تشغيل \u2068{name}\u2069',
    'workflowsHubLaunchTarget': 'التشغيل في',
    'workflowsHubLaunchNoLocalProject':
        'افتح مشروعًا محليًا لتشغيل مسار العمل هذا',
    'workflowsHubLaunchRequired': 'مطلوب',
    'workflowsHubLaunchScopeProject': 'المشروع',
    'workflowsHubLaunchScopeGlobal': 'عام',
    'workflowsHubLaunchNote':
        'يبدأ فورًا في جلسة جديدة في \u2068{project}\u2069',
    'workflowsHubLaunchCancel': 'إلغاء',
    'workflowsHubLaunchSubmit': 'تشغيل',
    'workflowsHubLaunchErrorRequired': 'مطلوب',
    'workflowsHubLaunchErrorInvalidNumber': 'يجب أن يكون رقمًا',
    'workflowsHubLaunchErrorInvalidJson': 'JSON غير صالح',
    'workflowsHubLaunchErrorInvalidName': 'اسم مسار العمل غير صالح',
    'workflowsHubLaunchErrorNotFound': 'تعذّر العثور على مسار العمل هذا',
    'workflowsHubLaunchErrorInvalidArgs': 'بعض المعاملات غير صالحة',
    'workflowsHubLaunchErrorCompileFailed': 'تعذّر ترجمة سكربت مسار العمل',
    'workflowsHubLaunchErrorSessionBusy': 'الجلسة مشغولة؛ حاول مرة أخرى',
    'workflowsHubLaunchErrorStartFailed': 'تعذّر بدء مسار العمل',
    'workflowsHubLaunchErrorUnsupported':
        'الوكيل الحالي لا يدعم تشغيل مسارات العمل مباشرة',
    'workflowsHubLaunchErrorGeneric': 'تعذّر بدء مسار العمل',
    'chatToolCallWorkflowSaveRunAction': 'حفظ',
    'chatToolCallWorkflowSaveRunRunAgain': 'تشغيل مرة أخرى',
    'chatToolCallWorkflowSaveRunStarting': 'جارٍ البدء…',
    'chatToolCallWorkflowSaveRunChip': 'تم الحفظ',
    'chatToolCallWorkflowSaveRunChipHint': 'العرض في مركز مسارات العمل',
    'chatToolCallWorkflowSaveRunAnnounceProject': 'تم الحفظ في المشروع',
    'chatToolCallWorkflowSaveRunAnnounceGlobal': 'تم الحفظ كمسار عمل عام',
    'chatToolCallWorkflowSaveRunTitle': 'حفظ مسار العمل',
    'chatToolCallWorkflowSaveRunLead': 'دع Reev ينقّحه ويحفظه',
    'chatToolCallWorkflowSaveRunLeadHint':
        'يستخلص Reev مسار عمل قابلًا لإعادة الاستخدام، ثم يطلب منك التأكيد.',
    'chatToolCallWorkflowSaveRunLeadSending': 'تم التسليم إلى Reev…',
    'chatToolCallWorkflowSaveRunLeadUnsupported':
        'لا يستطيع هذا الوكيل الحفظ مباشرة.',
    'chatToolCallWorkflowSaveRunOr': 'أو احفظه كما هو',
    'chatToolCallWorkflowSaveRunName': 'الاسم',
    'chatToolCallWorkflowSaveRunNamePlaceholder': 'pr-layered-review',
    'chatToolCallWorkflowSaveRunNameHelper':
        'أحرف وأرقام و - _ . ؛ 64 حرفًا كحد أقصى',
    'chatToolCallWorkflowSaveRunNameInvalid': 'أحرف وأرقام و - _ . فقط',
    'chatToolCallWorkflowSaveRunScopeRemoteOnly':
        'لا يمكن لمشروع بعيد الحفظ إلا داخل المشروع.',
    'chatToolCallWorkflowSaveRunDescription': 'الوصف',
    'chatToolCallWorkflowSaveRunDescriptionHelper':
        'يمكن إضافة وقت الاستخدام والمعاملات لاحقًا في مركز مسارات العمل.',
    'chatToolCallWorkflowSaveRunConsequence':
        'يكتب \u2068{path}\u2069؛ وبعد ذلك يعمل مرة أخرى بالاسم من الأتمتة ثم مسارات العمل.',
    'chatToolCallWorkflowSaveRunOverwrite':
        'لدى هذا المشروع مسار عمل بهذا الاسم؛ الحفظ يستبدله. تبقى سجلات تشغيله.',
    'chatToolCallWorkflowSaveRunShadowing': '\u2068{text}\u2069.',
    'chatToolCallWorkflowSaveRunSubmit': 'حفظ كما هو',
    'chatToolCallWorkflowSaveRunSubmitOverwrite': 'استبدال وحفظ كما هو',
    'chatToolCallWorkflowSaveRunSubmitSaving': 'جارٍ الحفظ…',
    'chatToolCallWorkflowSaveRunErrorInvalidName': 'أحرف وأرقام و - _ . فقط',
    'chatToolCallWorkflowSaveRunErrorRunNotFound':
        'ليس لهذا التشغيل سجل هنا، لذا لا يمكن حفظه مباشرة.',
    'chatToolCallWorkflowSaveRunErrorScriptMissing':
        'لم يحتفظ هذا التشغيل بسكربته، لذا استخدم المسار أعلاه.',
    'chatToolCallWorkflowSaveRunErrorTargetExists':
        'يوجد مسار عمل بهذا الاسم؛ أكّد الاستبدال واحفظ مرة أخرى.',
    'chatToolCallWorkflowSaveRunErrorCompileFailed':
        'لم يجتز السكربت فحص الأنواع؛ لم يُكتب شيء.',
    'chatToolCallWorkflowSaveRunErrorWriteError': 'فشلت الكتابة؛ لم يُحفظ شيء.',
    'chatToolCallWorkflowSaveRunErrorGeneric': 'فشل الحفظ.',
    'wfSaveTitle': 'حفظ مسار العمل هذا في المشروع؟',
    'wfSaveOverwriteTitle': 'استبدال مسار العمل المحفوظ الحالي؟',
    'wfSaveOverwriteHint':
        'يوجد مسار عمل بهذا الاسم في هذا المسار. الحفظ يستبدل الملف كله.',
    'wfSavePath': 'المسار',
    'wfSaveDescription': 'الوصف',
    'wfSaveWhenToUse': 'متى يُستخدم',
    'wfSaveArgs': 'المعاملات',
    'wfSaveArgsName': 'الاسم',
    'wfSaveArgsType': 'النوع',
    'wfSaveArgsRequired': 'مطلوب',
    'wfSaveArgsDefault': 'الافتراضي',
    'wfSaveArgsRequiredYes': 'مطلوب',
    'wfSaveArgsRequiredNo': 'اختياري',
    'wfSaveArgsShowAll': 'Show all {count} arguments',
    'wfSaveArgsShowFewer': 'عرض معاملات أقل',
    'wfSaveShowMore': 'عرض المزيد',
    'wfSaveShowLess': 'عرض أقل',
    'wfShowScript': 'عرض السكربت كاملًا',
    'wfHideScript': 'إخفاء السكربت الكامل',
    'wfTcWorkflowFallbackName': 'سكربت مسار العمل',
    'wfTcWorkflowSaveOverwrite': 'استبدال',
    'wfTcWorkflowSaveScopeLabel': 'النطاق',
    'wfTcWorkflowScopeGlobal': 'عام',
    'wfTcWorkflowSaveScopeGlobal': 'عام · مرئي من كل مشروع',
    'wfTcWorkflowSaveScopeProject': 'المشروع',
    'wfTcWorkflowSaveSaving': 'جارٍ حفظ مسار العمل',
    'wfTcWorkflowSaveSaved': 'تم حفظ مسار العمل',
    'remErrSrcRemoveCallbackMissing':
        'لا يمكن إزالة الجهاز لأن تنظيف اتصال سطح المكتب غير جاهز.',
    'remErrSrcRemoveCallbackFailed':
        'لا يمكن إزالة الجهاز لأن تنظيف الاتصال فشل. لم يُحذف شيء.',
    'remErrSrcRemovePersistFailed':
        'انقطع اتصال الجهاز لكن تعذّر حذف السجلات المحلية بالكامل. حاول لاحقًا.',
    'remErrAuthentication': 'فشلت مصادقة SSH',
    'remErrHostUnreachable': 'تعذّر الاتصال بالمضيف',
    'remErrConnectionTimeout': 'انتهت مهلة الاتصال',
    'remErrHostNotFound': 'المضيف غير موجود',
    'remErrHostKeyChanged': 'تغيّرت هوية المضيف',
    'remErrDownloadFailed': 'فشل التنزيل',
    'remErrUploadFailed': 'فشل الرفع',
    'remErrPreflightFailed': 'فشل فحص البيئة البعيدة',
    'remErrInstallFailed': 'فشل التثبيت عن بُعد',
    'remErrSpaceInsufficient': 'لا توجد مساحة كافية على الجهاز البعيد',
    'remErrPermissionDenied': 'رُفضت صلاحية الكتابة عن بُعد',
    'remErrConnectionCanceled': 'أُلغي الاتصال',
    'remErrUnknown': 'فشل الاتصال',
    'remErrSourceServerInstallRequired':
        'الجهاز البعيد غير مثبّت. أكّد التثبيت للمتابعة.',
    'remErrSourceServerIdentityChangePending':
        'تغيّرت هوية هدف الاتصال. أكّد ما إذا كنت تريد استخدامه كجهاز جديد.',
    'remErrSourceServerUpgradeRequired':
        'الجهاز البعيد غير متوافق مع إصدار Reev لسطح المكتب هذا ويجب ترقيته.',
    'remErrSourceServerRunningTasks':
        'ما زالت هناك مهام قيد التشغيل على الجهاز البعيد. انتظر انتهاءها أو أكّد التحديث القسري.',
    'remErrWorkspaceTaskIdentityConflict':
        'يحتوي هذا المجلد البعيد على تعارضات في هوية المهام لا يمكن دمجها تلقائيًا.',
    'remErrWorkspaceConfigConflict':
        'يحتوي هذا المجلد البعيد على تعارضات في الإعدادات لا يمكن دمجها تلقائيًا.',
    'remErrWorkspaceMigrationPlanDiverged':
        'ظهرت هوية جديدة لمساحة عمل أثناء إيقاف النقل مؤقتًا. راجع تقرير النقل قبل إعادة المحاولة.',
    'remErrWorkspaceSessionGenerationChanged':
        'تغيّرت قاعدة بيانات الجلسات أثناء إيقاف النقل مؤقتًا. استعد الجيل المسجّل قبل إعادة المحاولة.',
    'remErrBindCanceled': 'أُلغي ربط مساحة العمل البعيدة.',
    'remErrRecoveryBudgetExhausted':
        'توقفت الاستعادة التلقائية بعد \u2068{attempt}\u2069/{limit} محاولات. أعد الاتصال يدويًا للمحاولة مرة أخرى.',
    'remErrBindSessionMissing':
        'جلسة مساحة العمل البعيدة لم تعد متاحة. أعد الاتصال وحاول مرة أخرى.',
    'remErrWorkspaceDirectoryUnavailable':
        'مجلد المشروع البعيد غير موجود أو ليس مجلدًا أو يتعذّر الوصول إليه. تحقق من المجلد والصلاحيات ثم حاول مرة أخرى.',
    'remErrCredentialsRequired':
        'لا توجد بيانات اعتماد SSH صالحة (كلمة مرور أو مفتاح خاص). ارجع إلى الإعدادات لإضافتها.',
    'remErrRetryableHint': 'يمكنك المحاولة مرة أخرى لاحقًا.',
    'remSendUnavailable': 'انقطع اتصال الجهاز. الإرسال غير متاح.',
    'remErrHostUnreachableWsl': 'تعذّر الوصول إلى توزيعة WSL',
    'remErrHostUnreachableDocker': 'تعذّر الوصول إلى الحاوية',
    'remErrConnectionTimeoutWsl': 'انتهت مهلة الاتصال بـ WSL',
    'remErrConnectionTimeoutDocker': 'انتهت مهلة الاتصال بالحاوية',
    'remErrHostNotFoundWsl': 'التوزيعة غير موجودة',
    'remErrHostNotFoundDocker': 'الحاوية غير موجودة',
    'remErrPreflightFailedWsl': 'فشل فحص بيئة التوزيعة',
    'remErrPreflightFailedDocker': 'فشل فحص بيئة الحاوية',
    'remErrInstallFailedWsl': 'فشل التثبيت في التوزيعة',
    'remErrInstallFailedDocker': 'فشل التثبيت في الحاوية',
    'remErrSpaceInsufficientWsl': 'لا توجد مساحة كافية في التوزيعة',
    'remErrSpaceInsufficientDocker': 'لا توجد مساحة كافية في الحاوية',
    'remErrPermissionDeniedWsl': 'لا توجد صلاحية كتابة في التوزيعة',
    'remErrPermissionDeniedDocker': 'لا توجد صلاحية كتابة في الحاوية',
    'errBiz3102':
        'تجاوز هذا التشغيل الحد الأقصى لوقت التشغيل الواحد. أنشئ مهمة خارج الذروة جديدة للمتابعة.',
    'errBiz2007': 'الخدمة الرئيسية غير متاحة مؤقتًا. حاول مرة أخرى لاحقًا.',
    'errBiz429': 'ترسل الطلبات بسرعة كبيرة. حاول مرة أخرى لاحقًا.',
    'errCopyHeading': 'معلومات خطأ Reev',
    'errCopySummary': 'ملخص الخطأ',
    'errCopyTraceId': 'TraceID: {traceId}',
    'errCopyDetail': 'تفاصيل الخطأ',
    'elapsedMinutesSeconds': 'قيد التشغيل منذ {minutes} د {seconds} ث',
    'elapsedSeconds': 'قيد التشغيل منذ {seconds} ث',
    'csFilesOne': 'ملف واحد تغيّر',
    'csFilesOther': '{count} ملفات تغيّرت',
    'csReverted': 'تم التراجع',
    'csRewind': 'تراجع',
    'csCollapse': 'طيّ الملفات المتغيّرة',
    'csExpand': 'توسيع الملفات المتغيّرة',
    'csReview': 'مراجعة',
    'wfHolesLabel': 'الفجوات',
    'wfHolesNote': 'يتوقف التشغيل عند الفجوة حتى يملأها الوكيل.',
    'wfTitle': 'تشغيل مسار العمل هذا؟',
    'wfAmendTitle': 'تعديل مسار العمل هذا؟',
    'wfHoleTitle': 'ملء هذه الفجوة؟',
    'wfAmends': 'يعدّل التشغيل',
    'wfAmendsRunning': 'ما يزال قيد التشغيل، سيتم إيقافه',
    'wfAmendsScriptUnchanged': 'السكربت دون تغيير',
    'wfMaxConcurrency': 'بحد أقصى {count} وكلاء فرعيين في وقت واحد',
    'wfSubagentModel': 'يعمل الوكلاء الفرعيون على {model}',
    'wfSubagentModelDefault': 'افتراضيًا، يعمل الوكلاء الفرعيون على {model}',
    'wfRefine': 'تنقيح',
    'wfRefinePlaceholder': 'صف كيف يجب أن يتغير مسار العمل…',
    'wfSavedBadge': 'مسار عمل محفوظ',
    'wfSavedScopeProject': 'المشروع',
    'wfSavedArgs': 'المعاملات',
    'wfSaveOverwrite': 'استبدال',
    'wfSaveArgName': 'الاسم',
    'wfSaveArgType': 'النوع',
    'wfSaveArgRequired': 'مطلوب',
    'wfSaveArgDefault': 'الافتراضي',
    'wfSaveArgRequiredYes': 'مطلوب',
    'wfSaveArgRequiredNo': 'اختياري',
    'wfFallbackName': 'سكربت مسار العمل',
    'wfSettingsLimitLead': 'بحد أقصى',
    'wfSettingsLimitNone': 'لا حد خاصًا به',
    'wfSettingsLimitTrail': 'وكلاء فرعيين في وقت واحد',
    'wfSettingsModelLead': 'يعمل الوكلاء الفرعيون على',
    'wfSettingsModelLeadDefault': 'افتراضيًا، يعمل الوكلاء الفرعيون على',
    'wfSettingsModelNoCatalog': 'يبقى الوكلاء الفرعيون على نموذج الجلسة',
    'wfSettingsModelNoCatalogDefault':
        'افتراضيًا، يبقى الوكلاء الفرعيون على نموذج الجلسة',
    'wfSettingsModelNoCatalogReason': 'هذا الوكيل لا يملك كتالوج نماذج',
    'wfSettingsReset': 'العودة إلى القيمة المقترحة',
    'wfSettingsWas': 'كانت {value}',
    'wfAllowForSession': 'السماح دائمًا في هذه الجلسة',
    'wfAllowForSessionAdjusted':
        'هذا التشغيل بالإعدادات المعدّلة؛ التشغيلات اللاحقة لا تُسأل وتحمل إعداداتها الخاصة',
    'wfAllowForSessionDescription':
        'لا تسأل مرة أخرى عن مسارات العمل في هذه الجلسة',
    'wfAllowOnceAdjusted': 'تشغيل مرة واحدة بالإعدادات المعدّلة',
    'wfResultCompiled': 'تم التصريف',
    'wfResultToFix': '{count} بانتظار الإصلاح',
    'wfResultNotRun': 'لم يُشغَّل',
    'wfFeedbackTitle': 'ملاحظات المصرِّف',
    'wfFeedbackLede':
        'لم ينجح فحص الأنواع، فلم يعمل شيء. عادت الملاحظات إلى النموذج ليراجعها ويعيد الإرسال.',
    'wfFeedbackRule': 'القاعدة {code}',
    'wfTruncated': 'حُذفت بعض الملاحظات.',
    'wfGraphTruncated': 'الرسم أكبر من الحد، فحُذف بعض الوكلاء.',
    'wfEmptyGraph': 'تعذَّر تحليل أي خطوة من هذا السكربت.',
    'wfLocApprox': 'موضع تقريبي: موروث من الموقع الذي فُرِّعت منه هذه الخطوة.',
    'copyDetails': 'نسخ التفاصيل', 'detailsCopied': 'تم نسخ التفاصيل',
    'offlineMsg': 'أنت غير متصل. سترسل الرسائل عند إعادة الاتصال.',
    'reconnectingMsg': 'جارٍ إعادة الاتصال...', 'reconnect': 'إعادة الاتصال',
    'mentionEmpty': 'لا توجد نتائج', 'mentionLoading': 'جارٍ البحث...',
    'mentionError': 'تعذر البحث',
    'mentionPanel': 'اقتراحات', 'uploading': 'جارٍ الرفع',
    'uploadFailed': 'فشل الرفع. اضغط للإعادة',
    'mentionSearchHint': 'اكتب للبحث في الإضافات أو الملفات أو المحادثات',
    'mentionSessionsSearchHint': 'اكتب للبحث في الجلسات',
    'mentionSkillsSearchHint': 'اكتب للبحث في المهارات',
    'mentionEmptyResults': 'لا توجد نتائج مطابقة',
    'mentionPluginsTitle': 'الإضافات',
    'mentionPluginsEmpty': 'لا توجد إضافات متاحة',
    'mentionFilesTitle': 'الملفات', 'mentionFilesEmpty': 'لا توجد ملفات مطابقة',
    'mentionSessionsTitle': 'الجلسات',
    'mentionSessionsEmpty': 'لا توجد جلسات مطابقة',
    'mentionWhiteboardsTitle': 'السبورات',
    'mentionWhiteboardsEmpty': 'لا توجد سبورات بعد',
    'mentionSkillsTitle': 'المهارات',
    'mentionSkillsEmpty': 'لا توجد مهارات مطابقة',
    'mentionPluginsConflict': 'تعارض في الاسم؛ لا يمكن الإشارة إليه',
    'slashPanel': 'الأوامر',
    'slashSearchHint': 'اكتب للبحث في الأوامر أو المهارات أو الوكلاء',
    'slashCommandsTitle': 'الأوامر',
    'slashCommandsEmpty': 'لا توجد أوامر مطابقة',
    'slashSubagentsTitle': 'الوكلاء',
    'slashSubagentsEmpty': 'لا يوجد وكلاء مطابقون',
    'attachStrip': 'المرفقات',
    // INFERRED ar translations (old app had no ar locale).
    'addTitle': 'إضافة',
    'addAttachments': 'المرفقات',
    'addPlugins': 'الإضافات',
    'addSessions': 'الجلسات',
    'addContext': 'أضف سياقًا',
    'addCapabilities': 'اختر القدرات',
    'addSkills': 'اختر المهارات',
    'addSearchHint': 'اكتب للبحث في الإضافات والملفات والمحادثات',
    'modelSheetModels': 'النماذج',
    'modelSheetEffort': 'الجهد',
    'modelSheetManage': 'إدارة النماذج',
    'genUiWebLoading': 'جارٍ تحميل العرض التفاعلي...',
    'genUiWebErrorTitle': 'تعذر تحميل العرض التفاعلي',
    'genUiWebRetry': 'إعادة المحاولة',
    'genUiWebLibraryMissingTitle': 'العرض التفاعلي غير متاح دون اتصال',
    'genUiWebLibraryMissingBody':
        'اتصل بالإنترنت مرة واحدة لتنزيل المكتبة التفاعلية لهذا العنصر.',
    'genUiWebSnapshot': 'لقطة معاينة', 'genUiWebExpand': 'توسيع',
    'genUiWebCollapse': 'طي',
    'attach': 'إضافة ملف',
    'removeChip': 'إزالة',
    'default': 'اسأل قبل التعديل',
    'guarded': 'الوضع التلقائي',
    'plan': 'وضع التخطيط',
    'twop': 'وضع 2P',
    'dDefault': 'اسأل قبل تعديل الملفات.',
    'dGuarded': 'اسأل عند وجود مخاطرة.',
    'dPlan': 'خطط قبل التعديل؛ للقراءة فقط، بلا هوكس معدِّلة.',
    'dTwop': 'حلّل قاعدة بيانات بعيدة (للقراءة فقط) بأدوات SQL.',
    'dYolo': 'تشغيل بتأكيدات أقل.',
    'yolo': 'وصول كامل',
    'yoloConfirmTitle': 'تفعيل الوصول الكامل؟',
    'yoloConfirmBody':
        'سيتم تنفيذ كل تغيير دون سؤال مسبق: تعديل الملفات، وأوامر الطرفية، والوصول إلى الشبكة.',
    'yoloConfirmAck': 'أفهم أن التطبيق لن يطلب موافقتي مرة أخرى',
    'yoloConfirmCta': 'تفعيل الوصول الكامل',
    'mode': 'وضع الوصول',
    'connecting': 'جارٍ الاتصال...',
    'readOnly': 'جلسة للقراءة فقط',
    'empty': 'ابدأ محادثة',
    'turnNavLabel': 'خريطة استعلامات المحادثة',
    'turnNavJumpToQuery': 'الانتقال إلى الاستعلام {index}',
    'turnNavEmptyAssistant': 'لا يوجد نص من المساعد بعد',
    'turnNavRunningAssistant': 'المساعد لا يزال يعمل',
    'turnNavUserFallback': 'استعلام المستخدم',
    'reasoning': 'التفكير',
    'thought': 'فكّر',
    'thoughtFewSeconds': 'بضع ثوانٍ',
    'thoughtSeconds': '{n} ثانية',
    'thoughtOneSecond': 'ثانية واحدة',
    'thinking': 'يفكّر',
    'tool': 'أداة',
    'failed': 'فشل الإرسال',
    'dismiss': 'إخفاء',
    'hooksPending':
        '{count} من عناصر الهوك بانتظار المراجعة؛ معطّلة لهذه الجلسة',
    'reviewHooks': 'مراجعة',
    'workingFor': 'يعمل منذ {n} ث',
    'working': 'يعمل',
    'tool1': 'أداة واحدة',
    'toolN': '{n} أدوات',
    'interrupted': 'تمت المقاطعة',
    'subagentFinished': 'انتهى',
    'notRecommended': 'غير موصى به',
    'riskLow': 'خطورة منخفضة',
    'riskMedium': 'خطورة متوسطة',
    'riskHigh': 'خطورة عالية',
    'recommended': 'موصى به',
    'question': 'سؤال',
    'questionOf': '{i} من {n}',
    'skip': 'تخطي',
    // chat.elicitation.dismiss (app_localizations_ar.dart:21200).
    'questionDismiss': 'إغلاق',
    // chat.elicitation.countdownSeconds (app_localizations_ar.dart:21243).
    'chatElicitationCountdownSeconds': '{seconds} ث',
    'expandQuestion': 'توسيع السؤال',
    'collapseQuestion': 'طي السؤال',
    // app_localizations_ar.dart:21148, :21155.
    'originSubagent': 'وكيل فرعي',
    'originSubagentNamed': 'وكيل فرعي · \u2068{description}\u2069',
    'back': 'رجوع',
    'next': 'التالي',
    'submit': 'إرسال',
    'multiHint': 'اختر كل ما ينطبق',
    'singleHint': 'اختر خيارًا واحدًا',
    'other': 'أخرى...',
    'otherHint': 'اكتب إجابتك...',
    'careful': 'حذر',
    'normal': 'اسأل قبل التعديل',
    'auto': 'تلقائي',
  };

  /// Test/helper access without a BuildContext.
  factory PaneStrings.forLocale(Locale locale) => locale.languageCode == 'ar'
      ? const PaneStrings._(_ar, arabic: true)
      : const PaneStrings._(_en);

  static PaneStrings of(BuildContext c) {
    final code = Localizations.maybeLocaleOf(c)?.languageCode ??
        Directionality.of(c).name; // fallback unused in practice
    return code == 'ar'
        ? const PaneStrings._(_ar, arabic: true)
        : const PaneStrings._(_en);
  }

  String workedFor(int n) => _m['workedFor']!.replaceAll('{n}', '$n');
  String hooksPending(int count) =>
      _m['hooksPending']!.replaceAll('{count}', '$count');
  String toolCount(int n) =>
      n == 1 ? _m['tool1']! : _m['toolN']!.replaceAll('{n}', '$n');
  String retrying(int a, int n) =>
      _m['retrying']!.replaceAll('{a}', '$a').replaceAll('{n}', '$n');
  String workingFor(int n) => _m['workingFor']!.replaceAll('{n}', '$n');
  /// Both maps, for test/pane_strings_complete_test.dart: a key with one
  /// language and not the other renders blank, and nothing else notices.
  static Map<String, String> get englishMap => _en;
  static Map<String, String> get arabicMap => _ar;

  String t(String k) => _m[k] ?? k;

  /// t with {placeholder} interpolation.
  String tf(String k, [Map<String, String>? values]) {
    var out = t(k);
    values?.forEach((key, value) => out = out.replaceAll('{$key}', value));
    return out;
  }

  String of2(int i, int n) =>
      _m['questionOf']!.replaceAll('{i}', '$i').replaceAll('{n}', '$n');
  String ofDone(int d, int t) =>
      _m['ofDone']!.replaceAll('{done}', '$d').replaceAll('{total}', '$t');

  /// CLDR pick over the ICU plural tables (en: one/other; ar: full six).
  /// Public for formatMessage adapters whose original id is an ICU plural.
  String plural(String key, int count) => _plural(key, count);

  String _plural(String key, int count) {
    final forms = (arabic ? _pluralsAr : _pluralsEn)[key]!;
    final mod100 = count % 100;
    final form = !arabic
        ? (count == 1 ? 'one' : 'other')
        : count == 0
            ? 'zero'
            : count == 1
                ? 'one'
                : count == 2
                    ? 'two'
                    : mod100 >= 3 && mod100 <= 10
                        ? 'few'
                        : mod100 >= 11 && mod100 <= 99
                            ? 'many'
                            : 'other';
    return forms[form]!.replaceAll('{count}', '$count');
  }

  String wfTimelineRounds(int count) =>
      _plural('chatToolCallWorkflowTimelineRounds', count);
  String wfRosterMoreTitle(int count) =>
      _plural('chatToolCallWorkflowTimelineRosterMoreTitle', count);
  String wfRosterDoorFold(int count) =>
      _plural('chatToolCallWorkflowTimelineRosterDoorFold', count);
  String wfRosterDoorList(int count) =>
      _plural('chatToolCallWorkflowTimelineRosterDoorList', count);
  String wfMaxConcurrency(int count) =>
      _plural('chatPermissionWorkflowMaxConcurrency', count);
  String wfDigestHoles(int count) =>
      _plural('chatToolCallWorkflowDigestHoles', count);
  String trajSummaryCalls(int count) =>
      _plural('modelTrajectorySummaryCalls', count);
}
