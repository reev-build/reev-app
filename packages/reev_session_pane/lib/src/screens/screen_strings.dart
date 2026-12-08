import 'package:material_ui/material_ui.dart';

/// English + Arabic strings for the rewind, usage, subagents and automations
/// screens. Values may carry {name} placeholders filled by [ScreenStrings.t].
class ScreenStrings {
  ScreenStrings(this.lang);
  final String lang;
  bool get ar => lang == 'ar';

  static ScreenStrings of(BuildContext context) =>
      ScreenStrings(Localizations.localeOf(context).languageCode);

  String t(String key, [Map<String, Object> args = const {}]) {
    var s = (ar ? _ar[key] : null) ?? _en[key] ?? key;
    args.forEach((k, v) => s = s.replaceAll('{$k}', '$v'));
    return s;
  }

  static const _en = <String, String>{
    // shared
    'retry': 'Retry', 'cancel': 'Cancel', 'save': 'Save', 'close': 'Close',
    'back': 'Back', 'today': 'Today', 'tomorrow': 'Tomorrow',
    'yesterday': 'Yesterday',
    'success': 'Success', 'failed': 'Failed', 'running': 'Running',
    'skipped': 'Skipped',
    // rewind
    'rewindTitle': 'Rewind', 'rewindEmpty': 'Nothing to rewind',
    'rewindError': 'Could not load turns',
    'rewindHere': 'Rewind to here',
    'rewindSwipeHint': 'Swipe to rewind to this message',
    'rewindActions': 'Rewind options',
    'actRestoreAll': 'Restore code and conversation',
    'actRestoreAllHint': 'Files and chat go back to this point',
    'actConversation': 'Restore conversation only',
    'actConversationHint': 'Chat goes back, files stay as they are',
    'actCode': 'Restore code only',
    'actCodeHint': 'Files go back, chat stays as it is',
    'actSummarize': 'Summarize from here',
    'actSummarizeHint': 'Replace later messages with a short summary',
    'dryRun': 'Files that will change', 'dryRunNone': 'No files will change',
    'dryRunLoading': 'Checking files',
    'conflictTitle': 'Newer local changes', 'keepBoth': 'Keep both',
    'overwriteLocal': 'Overwrite local',
    'confirmRewind': 'Rewind', 'confirmSummarize': 'Summarize',
    'chooseConflict': 'Choose how to handle the conflicts',
    'turnDone': 'Done', 'turnCurrent': 'Current', 'turnUpcoming': 'Not run',
    'turnFailed': 'Failed',
    'filesSelected': '{n} of {total} files selected',
    // usage
    'usageTitle': 'Usage', 'usageEmpty': 'No usage yet',
    'usageError': 'Could not load usage',
    'session': 'This session', 'cost': 'Cost', 'tokens': 'Tokens',
    'cacheHit': 'Cache hit',
    'input': 'Input', 'output': 'Output', 'models': 'By model',
    'budgets': 'Budgets',
    'budgetOf': '{spent} of {limit}', 'overBudget': 'Over budget',
    'nearBudget': 'Close to the limit',
    'mobileData': 'Mobile data', 'wifiOnly': 'Wi-Fi only',
    'wifiOnlyHint': 'Pause large transfers on mobile data',
    'dataThisMonth': 'Used this month', 'daily': 'Daily cost',
    'dailyHeader': 'Last 7 days', 'recorder': 'Recorder',
    'share': '{pct}% of cost',
    // subagents
    'subTitle': 'Subagents', 'subEmpty': 'No subagents running',
    'subError': 'Could not load subagents',
    'subCancel': 'Cancel',
    'subSummary': '{running} running, {done} done, {failed} failed',
    // automations
    'autoTitle': 'Automations', 'autoEmpty': 'No automations yet',
    'autoError': 'Could not load automations',
    'tabAutomations': 'Automations', 'tabInbox': 'Inbox',
    'inboxEmpty': 'Inbox is empty',
    'inboxUnread': '{n} unread', 'newAuto': 'New automation',
    'templates': 'Templates', 'editAuto': 'Edit automation',
    'name': 'Name', 'prompt': 'What should it do?', 'schedule': 'Schedule',
    'time': 'Time', 'budget': 'Budget per run (USD)',
    'deleteAuto': 'Delete automation',
    'deleteAutoBody': 'This removes the automation and its run history.',
    'delete': 'Delete',
    'profile': 'Profile', 'enabled': 'Enabled', 'history': 'Run history',
    'edit': 'Edit',
    'every': 'Every hour', 'daily2': 'Daily', 'weekdays': 'Weekdays',
    'weekly': 'Weekly',
    // Machine-drafted Arabic, pending the owner's review: these six were the
    // last English fallbacks on this screen. If he rejects any of them, change
    // the Arabic value - do not delete the key, which would put the English
    // back into an Arabic build without anything going red.
    'monthly': 'Monthly', 'custom': 'Custom',
    'cronExpr': 'Cron expression',
    'cronInvalid': 'Use 5 fields, e.g. 0 9 * * 1-5',
    'once': 'Once', 'everyN': 'Every {n} min',
    'everyOne': 'Every 1 min', 'everyTwo': 'Every 2 min',
    'paused': 'Paused', 'nextAt': 'Next: {when}', 'lastAt': 'Last: {when}',
    'neverRun': 'Never ran',
    'missed': '{n} missed',
    'missedHint': '{n} runs were missed while the device was off',
    'approve': 'Approve', 'deny': 'Deny', 'approvalNeeded': 'Needs approval',
    'exactCommand': 'Exact command',
    'exactDiff': 'Exact change', 'resultReady': 'Result',
    'runFailed': 'Run failed', 'nameRequired': 'Name is required',
    'promptRequired': 'Describe what it should do',
    'budgetInvalid': 'Enter a number', 'useTemplate': 'Use template',
    'fromAuto': 'From {name}', 'sun': 'Sun', 'mon': 'Mon', 'tue': 'Tue',
    'wed': 'Wed', 'thu': 'Thu', 'fri': 'Fri', 'sat': 'Sat',
    'hourly': 'Hourly', 'at': 'at',
    'offline': 'Offline - showing cached data',
    'chAdded': 'Added', 'chModified': 'Modified', 'chDeleted': 'Deleted',
    'stQueued': 'Queued', 'stRunning': 'Running', 'stDone': 'Done',
    'stFailed': 'Failed', 'stCanceled': 'Canceled',
  };

  static const _ar = <String, String>{
    'retry': 'إعادة المحاولة',
    'cancel': 'إلغاء',
    'save': 'حفظ',
    'close': 'إغلاق',
    'back': 'رجوع',
    'today': 'اليوم',
    'tomorrow': 'غدا',
    'yesterday': 'أمس',
    'success': 'نجح',
    'failed': 'فشل',
    'running': 'قيد التشغيل',
    'skipped': 'تم التخطي',
    'rewindTitle': 'الرجوع للخلف',
    'rewindEmpty': 'لا شيء للتراجع عنه',
    'rewindError': 'تعذّر تحميل الدورات',
    'rewindHere': 'الرجوع إلى هنا',
    'rewindSwipeHint': 'اسحب للرجوع إلى هذه الرسالة',
    'rewindActions': 'خيارات الرجوع',
    'actRestoreAll': 'استعادة الكود والمحادثة',
    'actRestoreAllHint': 'تعود الملفات والمحادثة إلى هذه النقطة',
    'actConversation': 'استعادة المحادثة فقط',
    'actConversationHint': 'تعود المحادثة وتبقى الملفات كما هي',
    'actCode': 'استعادة الكود فقط',
    'actCodeHint': 'تعود الملفات وتبقى المحادثة كما هي',
    'actSummarize': 'تلخيص من هنا',
    'actSummarizeHint': 'استبدال الرسائل اللاحقة بملخص قصير',
    'dryRun': 'الملفات التي ستتغير',
    'dryRunNone': 'لن يتغير أي ملف',
    'dryRunLoading': 'جارٍ فحص الملفات',
    'conflictTitle': 'تغييرات محلية أحدث',
    'keepBoth': 'الإبقاء على الاثنين',
    'overwriteLocal': 'استبدال المحلي',
    'confirmRewind': 'رجوع',
    'confirmSummarize': 'تلخيص',
    'chooseConflict': 'اختر طريقة التعامل مع التعارضات',
    'turnDone': 'مكتملة',
    'turnCurrent': 'الحالية',
    'turnUpcoming': 'لم تُنفذ',
    'turnFailed': 'فشلت',
    'filesSelected': 'تم تحديد {n} من {total} ملفات',
    'usageTitle': 'الاستخدام',
    'usageEmpty': 'لا استخدام بعد',
    'usageError': 'تعذّر تحميل الاستخدام',
    'session': 'هذه الجلسة',
    'cost': 'التكلفة',
    'tokens': 'الرموز',
    'cacheHit': 'إصابة الذاكرة المؤقتة',
    'input': 'المدخلات',
    'output': 'المخرجات',
    'models': 'حسب النموذج',
    'budgets': 'الميزانيات',
    'budgetOf': '{spent} من {limit}',
    'overBudget': 'تجاوزت الميزانية',
    'nearBudget': 'قريب من الحد',
    'mobileData': 'بيانات الجوال',
    'wifiOnly': 'واي فاي فقط',
    'wifiOnlyHint': 'إيقاف التحويلات الكبيرة على بيانات الجوال',
    'dataThisMonth': 'المستخدم هذا الشهر',
    'daily': 'التكلفة اليومية',
    'dailyHeader': 'آخر 7 أيام',
    'recorder': 'المسجّل',
    'share': '⁨{pct}%⁩ من التكلفة',
    'subTitle': 'الوكلاء الفرعيون',
    'subEmpty': 'لا وكلاء فرعيين قيد التشغيل',
    'subError': 'تعذّر تحميل الوكلاء الفرعيين',
    'subCancel': 'إلغاء',
    'subSummary': '{running} يعمل، {done} مكتمل، {failed} فشل',
    'autoTitle': 'الأتمتة',
    'autoEmpty': 'لا توجد أتمتة بعد',
    'autoError': 'تعذّر تحميل الأتمتة',
    'tabAutomations': 'الأتمتة',
    'tabInbox': 'الوارد',
    'inboxEmpty': 'الوارد فارغ',
    'inboxUnread': '{n} غير مقروء',
    'newAuto': 'أتمتة جديدة',
    'templates': 'القوالب',
    'editAuto': 'تعديل الأتمتة',
    'name': 'الاسم',
    'prompt': 'ماذا يجب أن تفعل؟',
    'schedule': 'الجدول',
    'time': 'الوقت',
    'budget': 'الميزانية لكل تشغيل (دولار)',
    'deleteAuto': 'حذف الأتمتة',
    'deleteAutoBody': 'سيؤدي هذا إلى إزالة الأتمتة وسجل تشغيلها.',
    'delete': 'حذف',
    'profile': 'الملف',
    'enabled': 'مفعّلة',
    'history': 'سجل التشغيل',
    'edit': 'تعديل',
    'every': 'كل ساعة',
    'daily2': 'يوميًا',
    'weekdays': 'أيام العمل',
    'weekly': 'أسبوعيًا',
    'monthly': 'شهريًا',
    'custom': 'مخصص',
    'cronExpr': 'تعبير cron',
    'cronInvalid': 'استخدم 5 حقول، مثل ⁨0 9 * * 1-5⁩',
    'once': 'مرة واحدة',
    'everyN': 'كل {n} دقيقة',
    'everyOne': 'كل دقيقة',
    'everyTwo': 'كل دقيقتين',
    'paused': 'متوقفة',
    'nextAt': 'التالي: {when}',
    'lastAt': 'الأخير: {when}',
    'neverRun': 'لم تعمل بعد',
    'missed': 'فائت {n}',
    'missedHint': 'فاتت {n} تشغيلات بينما كان الجهاز مغلقا',
    'approve': 'موافقة',
    'deny': 'رفض',
    'approvalNeeded': 'تحتاج موافقة',
    'exactCommand': 'الأمر كما هو',
    'exactDiff': 'التغيير كما هو',
    'resultReady': 'النتيجة',
    'runFailed': 'فشل التشغيل',
    'nameRequired': 'الاسم مطلوب',
    'promptRequired': 'صف ما يجب أن تفعله',
    'budgetInvalid': 'أدخل رقما',
    'useTemplate': 'استخدام القالب',
    'fromAuto': 'من {name}',
    'sun': 'الأحد',
    'mon': 'الاثنين',
    'tue': 'الثلاثاء',
    'wed': 'الأربعاء',
    'thu': 'الخميس',
    'fri': 'الجمعة',
    'sat': 'السبت',
    'hourly': 'كل ساعة',
    'at': 'عند',
    'offline': 'غير متصل، تُعرض البيانات المخزّنة مؤقتًا',
    'chAdded': 'مضاف',
    'chModified': 'معدَّل',
    'chDeleted': 'محذوف',
    'stQueued': 'في الطابور',
    'stRunning': 'قيد التشغيل',
    'stDone': 'اكتمل',
    'stFailed': 'فشل',
    'stCanceled': 'أُلغي',
  };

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
