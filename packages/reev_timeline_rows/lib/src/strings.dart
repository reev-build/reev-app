import 'package:flutter/widgets.dart';

/// Row strings. Keys mirror the original en-US catalog ids. The i18n
/// pipeline owns the final ARB; this table lets the package render and test
/// standalone. Arabic values are machine drafted: add to the native review list.
class ReevRowStrings {
  const ReevRowStrings(this._m);
  final Map<String, String> _m;

  static const en = ReevRowStrings(_en);
  static const ar = ReevRowStrings(_ar);

  static ReevRowStrings of(BuildContext context) {
    final dir = Directionality.maybeOf(context);
    final lang = Localizations.maybeLocaleOf(context)?.languageCode;
    // RTL is Arabic-only today; MaterialApp without delegates reports 'en'.
    return (lang == 'ar' || dir == TextDirection.rtl) ? ar : en;
  }

  /// Localized value, or the raw wire value when this table has no entry.
  String enumLabel(String id, String raw) => _m[id] ?? raw;

  String size(int bytes) {
    if (bytes < 1024) return call('chat.row.size.bytes', {'n': bytes});
    if (bytes < 1024 * 1024) {
      return call('chat.row.size.kb', {'n': (bytes / 1024).toStringAsFixed(bytes < 10240 ? 1 : 0)});
    }
    return call('chat.row.size.mb', {'n': (bytes / 1048576).toStringAsFixed(1)});
  }

  String call(String id, [Map<String, Object> args = const {}]) {
    var s = _m[id] ?? id;
    for (final e in args.entries) {
      s = s.replaceAll('{${e.key}}', '${e.value}');
    }
    return s;
  }
}

const _en = <String, String>{
  // Reference key (packages/ui/src/i18n/locales/en-US.ts:1166 @82a618d4); the
  // product name is ours, not ZCode's.
  'conversation.row.unreadable': 'This message requires a newer version of REEV',
  // git.managedWorktree.* (en-US.ts:535-538 @82a618d4).
  'git.managedWorktree.created.title': 'Worktree created',
  'git.managedWorktree.creation.showOutput': 'Show output',
  'git.managedWorktree.creation.hideOutput': 'Hide output',
  'chat.contextCompaction.started': 'Compressing context',
  'chat.contextCompaction.skipped': 'Context is up to date; no compression needed',
  'chat.contextCompaction.completed': 'Context compressed',
  'chat.contextCompaction.completedAuto': 'Context automatically compressed',
  'chat.contextCompaction.failed': 'Context compression failed',
  'chat.contextCompaction.interrupted': 'Context compression interrupted',
  'chat.message.fork.derivedFrom': 'Forked from conversation',
  'chat.modelChange.using': 'Using {model}',
  'chat.goalVerification.checking': 'Verifying goal',
  'chat.goalVerification.incomplete': 'Goal incomplete, continuing',
  'chat.goalVerification.complete': 'Goal complete, ending task',
  'chat.summaryPanel.goalIterationValue': 'Iteration {count}',
  'chat.goalBanner.label': 'Goal',
  // Status panel works header: en 'Background work (%d)' / ar
  // 'العمل في الخلفية (%d)'. {count} carries the %d. Fold into the ARB via
  // the i18n pipeline (this table is the package stand-in).
  'chat.backgroundWorks.header': 'Background work ({count})',
  // Elapsed label on a background work row (reference
  // formatBackgroundTaskElapsedLabel, BackgroundTaskElapsedLabel.tsx:9-30).
  'chat.longRunning.elapsedSeconds': 'Running for {seconds}s',
  'chat.longRunning.elapsedMinutesSeconds': 'Running for {minutes}m {seconds}s',
  // Reference's own key for the works Stop control (chat.statusPanel.runningStop).
  'chat.statusPanel.runningStop': 'Stop',
  // Status panel Progress section (reference chat.statusPanel.todo*). The
  // values are the approved ARB strings, mirrored here for package-standalone
  // rendering; no new keys.
  'chat.statusPanel.todo': 'Progress',
  'chat.statusPanel.todoCompletedFold': '{count} completed',
  'chat.statusPanel.todoEarlierFold': '{count} earlier',
  'chat.statusPanel.todoLaterFold': '{count} later',
  'chat.statusPanel.todoWaitingFold': '{count} waiting',
  'chat.summaryPanel.showPanel': 'Expand status',
  'chat.summaryPanel.showMini': 'Collapse to capsule',
  'chat.summaryPanel.displayMode': 'Status panel display mode',
  'chat.summaryPanel.displayModeAuto': 'Auto expand',
  // Was missing from this table while the capsule used it, so a session with
  // file changes drew the raw key on the capsule (fixed in d238).
  'chat.statusPanel.changes': 'Changes',
  'chat.statusPanel.planFallback': 'Plan',
  // Status panel Plans section (reference chat.statusPanel.sessionPlans and
  // openPlan). Values copied from the ported catalog, not drafted here.
  'chat.statusPanel.sessionPlans': 'Plans',
  'chat.statusPanel.openPlan': 'Open plan: {title}',
  'chat.statusPanel.endedWorkflows': 'Ended workflows',
  'chat.summaryPanel.runningBackgroundTasksMiniValue': '{count} background',
  'chat.statusPanel.runningAgentsValue': '{count} running',
  // Workflows / Agents sections of the status card (d238).
  'chat.statusPanel.workflows': 'Workflows',
  'chat.statusPanel.workflowsLive': '{count} live',
  'chat.statusPanel.agents': 'Agents',
  'chat.statusPanel.endedAgents': 'Ended agents',
  // Run state words: the app's existing catalog text, same keys, so the two
  // surfaces cannot drift.
  'chat.toolCall.workflow.fallbackName': 'Workflow script',
  'chat.toolCall.workflow.run.status.pending': 'Pending',
  'chat.toolCall.workflow.run.status.running': 'Running',
  'chat.reasoning.thinking': 'Thinking',
  'chat.reasoning.thought': 'Thought',
  // Message action bar (reference ConversationRowView MessageActions).
  'chat.message.copy': 'Copy',
  'chat.message.copy.copied': 'Copied',
  'chat.message.edit': 'Edit',
  'chat.message.fork': 'Fork',
  'chat.message.anchor': 'Anchor',
  'chat.message.readAloud': 'Read aloud',
  'chat.message.retryStronger': 'Retry with stronger model',
  'chat.message.stopReading': 'Stop reading',
  'chat.message.like': 'Like',
  'chat.message.liked': 'Liked',
  'chat.message.dislike': 'Dislike',
  'chat.message.disliked': 'Disliked',
  'chat.message.time.yesterday': 'Yesterday {time}',
  'chat.reasoning.durationFewSeconds': 'a few seconds',
  'chat.reasoning.durationSeconds': '{seconds} seconds',
  'chat.hooks.label': 'Hooks',
  'chat.hooks.state.running': 'Running',
  'chat.hooks.state.completed': 'Completed',
  'chat.hooks.state.blocked': 'Blocked',
  'chat.hooks.state.failed': 'Failed',
  'chat.hooks.state.cancelled': 'Cancelled',
  'chat.hooks.state.timedOut': 'Timed out',
  'chat.hooks.source.user': 'User',
  'chat.hooks.source.project': 'Workspace',
  'chat.hooks.source.plugin': 'Plugin',
  'chat.pendingCommand.resend': 'Send again',
  'chat.pendingCommand.dismiss': 'Dismiss',
  'chat.quota.action.upgrade': 'Upgrade',
  'chat.quota.close': 'Close',
  'chat.opening.workingForYou': 'Wait — we are working for you…',
  'chat.opening.preparingConversation': 'Preparing your conversation…',
  'chat.opening.almostThere': 'Almost there…',
  'chat.opening.loadingLatest': 'Loading the latest messages…',
  'chat.row.turn': 'turn',
  'chat.row.turn.userInput': 'You',
  'chat.row.turn.backgroundResult': 'Background result',
  'chat.row.turn.goalContinuation': 'Goal continuation',
  'chat.row.turn.editRerun': 'Edit and rerun',
  'chat.row.turn.workflowLaunch': 'Workflow',
  'chat.row.turn.state.running': 'Running',
  'chat.row.turn.state.completedSuccess': 'Done',
  'chat.row.turn.state.completedInterrupted': 'Stopped',
  'chat.row.turn.state.failed': 'Failed',
  'chat.row.goal.active': 'Active',
  'chat.row.goal.paused': 'Paused',
  'chat.row.goal.complete': 'Complete',
  'chat.row.goal.budget_limited': 'Budget limited',
  'chat.row.size.bytes': '{n} B',
  'chat.row.size.kb': '{n} KB',
  'chat.row.size.mb': '{n} MB',
  'chat.pendingCommand.discarded': 'An input sent before the app restarted could not be confirmed as sent. Check the conversation before sending it again.',
  'chat.modelChange.switched': 'Model switched {from} → {to}',
  'chat.quota.startPlan.modelVeryLow': '{model} has {percent} of its plan quota remaining ({remaining} tokens).',
  'chat.quota.startPlan.modelExhausted': 'All available quota for {model} has been used up. Switch models or upgrade your plan.',
  'chat.quota.startPlan.dailyExhausted': 'Your Start Plan quota has been used up. Upgrade your plan or wait for the quota to reset.',
  'chat.quota.startPlan.concurrentLimit': 'The system is busy. Please switch models, upgrade your account, or try again later.',
  'chat.quota.providerLimited': 'The current account quota or plan limit has been reached. Upgrade or adjust the plan to continue.',
  'chat.row.guided': 'Guided',
  'chat.message.turnSteer.pending': 'Waiting to steer the current run…',
  'chat.row.epilogue.show': 'Show details',
  'chat.row.epilogue.hide': 'Hide details',
  'chat.row.origin.backgroundResult': 'Background result',
  'chat.row.origin.goalContinuation': 'Goal continuation',
  'chat.row.origin.mailbox': 'Message from another session',
  'chat.row.origin.synthetic': 'System',
  'chat.row.origin.workflowLaunch': 'Workflow',
  'chat.row.state.interrupted': 'Stopped',
  'chat.row.state.failed': 'Failed',
  'chat.row.tool.status.inputStreaming': 'Preparing',
  'chat.row.tool.status.pendingApproval': 'Needs approval',
  // The bridge emits awaitingApproval for a tool parked on a person's answer
  // (backend/crates/reev-protocol/src/v4_bridge.rs:288), and the app treats it as a
  // waiting state (app/lib/screens/state_session_controller.dart:2592). The word is
  // the reference catalog's own chat.permission.awaitingApproval (app_en.arb:27628).
  'chat.row.tool.status.awaitingApproval': 'Awaiting approval',
  'chat.row.tool.status.running': 'Running',
  'chat.row.tool.status.success': 'Done',
  'chat.row.tool.status.error': 'Error',
  'chat.row.tool.parameters': 'Parameters',
  'chat.row.tool.result': 'Result',
  'chat.row.tool.error': 'Error',
  'chat.row.tool.copy': 'Copy',
  'chat.row.tool.wrap': 'Toggle line wrapping',
  'chat.row.tool.status.cancelled': 'Cancelled',
  'chat.row.subagent.running': 'Running',
  'chat.row.subagent.success': 'Done',
  'chat.row.subagent.failed': 'Failed',
  'chat.row.subagent.cancelled': 'Cancelled',
  'chat.row.bytes': '{count} bytes',
  'chat.row.pending.title': 'Waiting for your answer',
  'chat.row.status.running': 'Working',
  'chat.row.status.idle': 'Idle',
  'chat.row.status.files': '{files} files',
};

const _ar = <String, String>{
  'conversation.row.unreadable': 'هذه الرسالة تحتاج إصدارًا أحدث من REEV',
  'git.managedWorktree.created.title': 'تم إنشاء شجرة العمل',
  'git.managedWorktree.creation.showOutput': 'إظهار الناتج',
  'git.managedWorktree.creation.hideOutput': 'إخفاء الناتج',
  'chat.contextCompaction.started': 'جارٍ ضغط السياق',
  'chat.contextCompaction.skipped': 'السياق محدّث ولا حاجة للضغط',
  'chat.contextCompaction.completed': 'تم ضغط السياق',
  'chat.contextCompaction.completedAuto': 'تم ضغط السياق تلقائيًا',
  'chat.contextCompaction.failed': 'فشل ضغط السياق',
  'chat.contextCompaction.interrupted': 'تم إيقاف ضغط السياق',
  'chat.message.fork.derivedFrom': 'مشتقة من محادثة',
  'chat.modelChange.using': 'استخدام {model}',
  'chat.goalVerification.checking': 'جارٍ التحقق من الهدف',
  'chat.goalVerification.incomplete': 'الهدف غير مكتمل، سيتم المتابعة',
  'chat.goalVerification.complete': 'اكتمل الهدف، إنهاء المهمة',
  'chat.summaryPanel.goalIterationValue': 'التكرار {count}',
  'chat.goalBanner.label': 'الهدف',
  'chat.backgroundWorks.header': 'العمل في الخلفية ({count})',
  'chat.longRunning.elapsedSeconds': 'قيد التشغيل منذ {seconds} ث',
  'chat.longRunning.elapsedMinutesSeconds':
      'قيد التشغيل منذ {minutes} د {seconds} ث',
  'chat.statusPanel.runningStop': 'إيقاف',
  'chat.statusPanel.todo': 'التقدّم',
  'chat.statusPanel.todoCompletedFold': '{count} مكتملة',
  'chat.statusPanel.todoEarlierFold': '{count} سابقة',
  'chat.statusPanel.todoLaterFold': '{count} لاحقة',
  'chat.statusPanel.todoWaitingFold': '{count} منتظرة',
  'chat.summaryPanel.showPanel': 'توسيع الحالة',
  'chat.summaryPanel.showMini': 'الطيّ إلى كبسولة',
  'chat.summaryPanel.displayMode': 'وضع عرض لوحة الحالة',
  'chat.summaryPanel.displayModeAuto': 'توسيع تلقائي',
  'chat.statusPanel.changes': 'التغييرات',
  'chat.statusPanel.planFallback': 'خطة',
  'chat.statusPanel.sessionPlans': 'الخطط',
  'chat.statusPanel.openPlan': 'فتح الخطة: {title}',
  'chat.statusPanel.endedWorkflows': 'مسارات العمل المنتهية',
  'chat.summaryPanel.runningBackgroundTasksMiniValue': '{count} في الخلفية',
  'chat.statusPanel.runningAgentsValue': '{count} قيد التشغيل',
  'chat.statusPanel.workflows': 'مسارات العمل',
  'chat.statusPanel.workflowsLive': '{count} قيد التشغيل',
  'chat.statusPanel.agents': 'الوكلاء',
  'chat.statusPanel.endedAgents': 'الوكلاء المنتهون',
  'chat.toolCall.workflow.fallbackName': 'سكربت مسار العمل',
  'chat.toolCall.workflow.run.status.pending': 'معلّق',
  'chat.toolCall.workflow.run.status.running': 'قيد التشغيل',
  'chat.reasoning.thinking': 'يفكّر',
  'chat.reasoning.thought': 'فكّر',
  // Arabic values machine drafted: add to the native review list.
  'chat.message.copy': 'نسخ',
  'chat.message.copy.copied': 'تم النسخ',
  'chat.message.edit': 'تعديل',
  'chat.message.fork': 'تفريع',
  'chat.message.anchor': 'تثبيت',
  'chat.message.readAloud': 'قراءة بصوت عالٍ',
  'chat.message.retryStronger': 'أعد المحاولة بنموذج أقوى',
  'chat.message.stopReading': 'إيقاف القراءة',
  'chat.message.like': 'إعجاب',
  'chat.message.liked': 'أعجبني',
  'chat.message.dislike': 'عدم إعجاب',
  'chat.message.disliked': 'لم يعجبني',
  'chat.message.time.yesterday': 'أمس {time}',
  'chat.reasoning.durationFewSeconds': 'بضع ثوانٍ',
  'chat.reasoning.durationSeconds': '{seconds} ثانية',
  'chat.hooks.label': 'الخطافات',
  'chat.hooks.state.running': 'قيد التشغيل',
  'chat.hooks.state.completed': 'اكتمل',
  'chat.hooks.state.blocked': 'محظور',
  'chat.hooks.state.failed': 'فشل',
  'chat.hooks.state.cancelled': 'أُلغي',
  'chat.hooks.state.timedOut': 'انتهت المهلة',
  'chat.hooks.source.user': 'المستخدم',
  'chat.hooks.source.project': 'مساحة العمل',
  'chat.hooks.source.plugin': 'إضافة',
  'chat.pendingCommand.resend': 'إرسال مرة أخرى',
  'chat.pendingCommand.dismiss': 'تم',
  'chat.quota.action.upgrade': 'ترقية',
  'chat.quota.close': 'إغلاق',
  'chat.opening.workingForYou': 'لحظة، نعمل من أجلك…',
  'chat.opening.preparingConversation': 'جارٍ تجهيز محادثتك…',
  'chat.opening.almostThere': 'اقتربنا…',
  'chat.opening.loadingLatest': 'جارٍ تحميل أحدث الرسائل…',
  'chat.row.turn': 'دور',
  'chat.row.turn.userInput': 'أنت',
  'chat.row.turn.backgroundResult': 'نتيجة في الخلفية',
  'chat.row.turn.goalContinuation': 'متابعة الهدف',
  'chat.row.turn.editRerun': 'تعديل وإعادة التشغيل',
  'chat.row.turn.workflowLaunch': 'سير العمل',
  'chat.row.turn.state.running': 'قيد التشغيل',
  'chat.row.turn.state.completedSuccess': 'تم',
  'chat.row.turn.state.completedInterrupted': 'متوقف',
  'chat.row.turn.state.failed': 'فشل',
  'chat.row.goal.active': 'نشط',
  'chat.row.goal.paused': 'متوقف مؤقتًا',
  'chat.row.goal.complete': 'مكتمل',
  'chat.row.goal.budget_limited': 'وصل للحد',
  'chat.row.size.bytes': '{n} بايت',
  'chat.row.size.kb': '{n} ك.ب',
  'chat.row.size.mb': '{n} م.ب',
  'chat.pendingCommand.discarded': 'تعذّر التأكد من وصول إدخال أُرسل قبل إعادة تشغيل التطبيق. راجع المحادثة قبل إرساله مرة أخرى.',
  'chat.modelChange.switched': 'تم تبديل النموذج \u2068{from}\u2069 ← \u2068{to}\u2069',
  'chat.quota.startPlan.modelVeryLow': 'بقي لدى \u2068{model}\u2069 {percent} من حصة الخطة (\u2068{remaining}\u2069 رمز).',
  'chat.quota.startPlan.modelExhausted': 'استُنفدت كل الحصة المتاحة لـ \u2068{model}\u2069. بدّل النموذج أو رقِّ خطتك.',
  'chat.quota.startPlan.dailyExhausted': 'استُنفدت حصة Start Plan. رقِّ خطتك أو انتظر إعادة ضبط الحصة.',
  'chat.quota.startPlan.concurrentLimit': 'النظام مشغول. بدّل النموذج أو رقِّ حسابك أو حاول لاحقًا.',
  'chat.quota.providerLimited': 'بلغت حصة الحساب أو حد الخطة الحالي. رقِّ الخطة أو عدّلها للمتابعة.',
  'chat.row.guided': 'موجَّه',
  // DRAFT pending Ahmed's approval (sent to main 03:26); swap the wording
  // freely, the row renders whatever this key holds.
  'chat.message.turnSteer.pending': 'بانتظار توجيه الجولة الحالية…',
  'chat.row.epilogue.show': 'عرض التفاصيل',
  'chat.row.epilogue.hide': 'إخفاء التفاصيل',
  'chat.row.origin.backgroundResult': 'نتيجة في الخلفية',
  'chat.row.origin.goalContinuation': 'متابعة الهدف',
  'chat.row.origin.mailbox': 'رسالة من جلسة أخرى',
  'chat.row.origin.synthetic': 'النظام',
  'chat.row.origin.workflowLaunch': 'سير العمل',
  'chat.row.state.interrupted': 'متوقف',
  'chat.row.state.failed': 'فشل',
  'chat.row.tool.status.inputStreaming': 'قيد التجهيز',
  'chat.row.tool.status.pendingApproval': 'بانتظار الموافقة',
  // Same reference key, Arabic from the approved catalog (app_ar.arb:2476).
  // Native review: awaitingApproval and pendingApproval share this Arabic while
  // English distinguishes them.
  'chat.row.tool.status.awaitingApproval': 'بانتظار الموافقة',
  'chat.row.tool.status.running': 'قيد التشغيل',
  'chat.row.tool.status.success': 'تم',
  'chat.row.tool.status.error': 'خطأ',
  'chat.row.tool.parameters': 'المعاملات',
  'chat.row.tool.result': 'النتيجة',
  'chat.row.tool.error': 'الخطأ',
  'chat.row.tool.copy': 'نسخ',
  'chat.row.tool.wrap': 'تبديل التفاف الأسطر',
  'chat.row.tool.status.cancelled': 'أُلغي',
  'chat.row.subagent.running': 'قيد التشغيل',
  'chat.row.subagent.success': 'تم',
  'chat.row.subagent.failed': 'فشل',
  'chat.row.subagent.cancelled': 'أُلغي',
  'chat.row.bytes': '{count} بايت',
  'chat.row.pending.title': 'بانتظار إجابتك',
  'chat.row.status.running': 'يعمل',
  'chat.row.status.idle': 'خامل',
  'chat.row.status.files': '{files} ملفات',
};
