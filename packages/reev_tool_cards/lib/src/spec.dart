import 'package:flutter/widgets.dart';
import 'package:reev_diff_viewer/reev_diff_viewer.dart' show ReevDiffLabels;
import 'package:reev_l10n/reev_l10n.dart';

import 'model.dart';

/// Bytes as a reader counts them: 1023 B, 1.5 KB, 879 KB, 4.8 MB. Powers of
/// 1024, one decimal below 100 of a unit, a whole number above it, so the note
/// stays short and never claims more precision than a log's size deserves.
String formatByteCount(int n) {
  if (n < 1024) return '$n B';
  final kb = n / 1024;
  if (kb < 100) return '${kb.toStringAsFixed(1)} KB';
  if (kb < 1024) return '${kb.round()} KB';
  final mb = kb / 1024;
  if (mb < 100) return '${mb.toStringAsFixed(1)} MB';
  return '${mb.round()} MB';
}

/// Strings for card labels. Ids are stable; en + ar only.
class ToolStrings {
  final String locale;
  const ToolStrings(this.locale);
  static const _en = {
    'read': 'Read',
    'edit': 'Edit',
    'write': 'Write',
    'create': 'Create',
    'delete': 'Delete',
    'search': 'Search',
    'web': 'Fetch',
    'terminal': 'Terminal',
    'explore': 'Explore',
    'changes': 'Changes',
    'todo': 'Todo',
    'agent': 'Agent',
    'ask': 'Question',
    'skill': 'Skill',
    'message': 'Message',
    'task': 'Task output',
    'taskStop': 'Stop task',
    'sending': 'Sending',
    'cua': 'Computer use',
    'submitResult': 'Submit result',
    'wfQuestion': 'Workflow question',
    'wfRow': 'Workflow step',
    'wfFilling': 'Filling hole',
    'wfFilled': 'Filled hole',
    'wfValidating': 'Validating workflow',
    'wfScript': 'Script',
    'wfFeedback': 'Compiler feedback',
    'wfLede':
        'Typecheck did not pass, so nothing ran. The feedback went back to the model to revise and resubmit.',
    'wfRule': 'rule {code}',
    'wfNotRun': 'not run',
    'subSubmitting': 'Submitting result',
    'subSubmitted': 'Result submitted',
    'subRejected': 'Submission rejected',
    'subStopped': 'Submission stopped',
    'secResult': 'Submitted result',
    'rqAnswering': 'Answering question',
    'rqAnswered': 'Answered question',
    'rqId': 'Question ID',
    'secAnswer': 'Answer',
    'secOutcome': 'Outcome',
    'rqName': 'Answer',
    'esAsking': 'Asking the main agent',
    'esAsked': 'Asked the main agent',
    'secQuestion': 'Question',
    'secContext': 'Context',
    'esName': 'Question',
    'plan': 'Plan',
    'mode': 'Mode',
    'mcpDetails': 'View call details',
    'mcpResult': 'Result',
    'mcpCopy': 'Copy result',
    'mcpWrap': 'Toggle line wrapping',
    'mcpDesc': 'Description',
    'mcpParams': 'Parameters',
    'mcp': 'MCP',
    'autoDefault': 'Scheduled task',
    'autoCreated': 'Created',
    'autoOpen': 'Go to scheduled tasks',
    'schHourly': 'Every hour at :{m}',
    'schDaily': 'Daily at {t}',
    'schWeekdays': 'Every weekday at {t}',
    'schWeekly': 'Weekly on {d} at {t}',
    'schMonthly': 'Monthly on day {d} at {t}',
    'schMinutes': 'Every {n} minutes',
    'schHours': 'Every {n} hours at :{m}',
    'schDays': 'Every {n} days at {t}',
    'schWeeks': 'Every {n} weeks on {d} at {t}',
    'schMonths': 'Every {n} months on day {d} at {t}',
    'schOnce': 'One-time',
    'days': 'Sun,Mon,Tue,Wed,Thu,Fri,Sat',
    'am': 'AM',
    'pm': 'PM',
    'repl': 'Node.js',
    'tool': 'Tool',
    'automation': 'Automation',
    'workflow': 'Workflow',
    'running': 'Running',
    'done': 'Done',
    'failed': 'Failed',
    'stopped': 'Stopped',
    'pending': 'Pending',
    'showMore': 'Show more',
    'exitCode': 'Exit code {code}',
    'elapsedSeconds': '{s}s',
    'elapsedMinutes': '{m}m {s}s',
    'showLess': 'Show less',
    'copy': 'Copy',
    'truncated': 'Output truncated',
    'wfTrunc': 'Some diagnostics were omitted.',
    'exit': 'Exit',
    'timedOut': 'Timed out',
    'background': 'Background',
    'files': 'files',
    'commands': 'commands',
    'steps': 'steps',
    'input': 'Input',
    'output': 'Output',
    'error': 'Error',
    'permRequired': 'Permission required',
    'permAwaiting': 'Awaiting approval',
    'permAllow': 'Allow',
    'permAllowD': 'Allow only this time',
    'permAlways': 'Always allow in this project',
    'permAlwaysD': 'Do not ask again for the same file operation',
    'permFull': 'Full access',
    'permFullD': 'Grant the agent full access without further confirmation.',
    'permDeny': 'Deny',
    'permDenyD': 'Reject it for now',
    'permTell': 'Tell the model what to do instead...',
    'permHint': 'Use Tab / arrow keys to choose, then press Enter to confirm',
    'permConfirm': 'Confirm',
    'planView': 'View full plan',
    'planCopy': 'Copy',
    'planCopied': 'Copied',
    'fetching': 'Fetching',
    'offpeakTitle': 'Idle-time task',
    'offpeakQueued': 'Queued for idle-time compute',
    'offpeakPosition': '#{position} in queue',
    'offpeakSession': 'Runs in this session',
    'offpeakOpen': 'Go to idle-time tasks',
    'runsListing': 'Listing workflow runs',
    'runsTitle': 'Workflow runs',
    // chatToolCallWorkflowGetRunFetching / GetRunFetched / FallbackName,
    // packages/reev_l10n/lib/l10n/app_en.arb:25319, :25323, :24175.
    'wfRunFetching': 'Checking workflow status',
    'wfRunFetched': 'Workflow status',
    'wfFallbackName': 'Workflow script',
    // chatToolCallWorkflowResumeRun{Resuming,Label,InBackground,Hint} and
    // chatToolCallWorkflow{Models,List}{Listing,Listed}, app_en.arb:25606, :25610,
    // :25614, :25618, :24759, :24763, :24747, :24751.
    'wfResumeResuming': 'Resuming workflow run',
    'wfResumeLabel': 'Workflow run resumed',
    'wfResumeInBackground': 'Running in background',
    'wfResumeHint': 'The run continues under the same run ID: finished steps are replayed from the journal, unfinished ones are dispatched again. A completion notification with the final output will arrive.',
    'modelsListing': 'Listing models',
    'modelsListed': 'Available models',
    'wfSavedListing': 'Listing saved workflows',
    'wfSavedListed': 'Saved workflows',
    'runsOne': '1 run',
    'runsN': '{count} runs',
    'runsNone': 'No workflow runs yet',
    'runsTruncated': 'Showing the most recent runs only',
    'runPending': 'Pending',
    'runRunning': 'Running',
    'runCompleted': 'Completed',
    'runErrored': 'Errored',
    'runStopped': 'Stopped',
    'stopUser': 'by you',
    'stopModel': 'by the agent',
    'stopProvider': 'model error',
    'stopInterrupted': 'process exited',
    'stopSuperseded': 'superseded',
    'thisSession': 'this session',
    'possiblyInterrupted': 'possibly interrupted',
    'askAsking': 'Asking questions',
    'askAsked': 'Asked',
    'askOne': '1 question',
    'askN': '{count} questions',
    'askNoAnswer': 'No answer provided',
    'askNoAnswerAuto': 'No answer; continued automatically',
    'fetch': 'Fetch',
    'subagent': 'SubAgent',
    // The reference's own keys for this card, values copied from the ported
    // catalog (agent.tsx:208 @82a618d4 fallback label, agent.tsx:222-236 action label).
    'chat.toolCall.agent.fallback': 'SubAgent',
    'chat.toolCall.agent.openInSidePane': 'Open in side pane',
    'skillRunning': 'Running skill',
    'skillRan': 'Ran skill',
    'todoUpdating': 'Updating todos',
    'todoUpdated': 'Updated todo',
    'emptyExplore': '0 files',
    'fetch1': 'fetch',
    'fetchN': 'fetches',
    'search1': 'search',
    'searchN': 'searches',
    'list1': 'list',
    'listN': 'lists',
    'file1': 'file',
    'fileN': 'files',
    'reading': 'Reading',
    'searching': 'Searching',
    'editing': 'Editing',
    'writing': 'Writing',
    'deleting': 'Deleting',
    'noOutput': 'No output.',
    'awaitingApproval': 'Waiting for approval',
    'showFullCommand': 'Show full command',
    'collapse': 'Collapse',
    'currentTask': 'Current task',
    'workedFor': 'Worked for {d}',
    'workingFor': 'Working for {d}',
    'toolsCount': '{d} tools',
    'todoProgress': 'Progress',
    'todoCompletedFold': '{d} completed',
    'todoEarlierFold': '{d} earlier',
    'todoLaterFold': '{d} later',
    'todoWaitingFold': '{d} waiting',
    'worked': 'Worked',
    'stoppedWord': 'Stopped',
    'interrupted': 'Interrupted by a new message',
    // Our own tools (identity.dart families with no reference renderer).
    'codeSearch': 'Code search',
    'codeSearching': 'Searching code',
    'repoMap': 'Repo map',
    'repoMapping': 'Mapping repo',
    'sessionSearch': 'Session search',
    'sessionSearching': 'Searching sessions',
    'sessionContext': 'Session context',
    'recall': 'Recall',
    'recalling': 'Recalling',
    'doctor': 'Diagnostics',
    'harness': 'Harness',
    'providers': 'Providers',
    'browser': 'Browser',
    'database': 'Database',
    'goal': 'Goal',
    'noGoal': 'No goal set',
    'memory': 'Memory',
    'result1': 'result',
    'resultN': 'results',
    'scopeThis': 'this session',
    'offset': 'offset',
    'allChecks': 'all checks',
  };
  static const _ar = {
    'read': 'قراءة',
    'edit': 'تعديل',
    'write': 'كتابة',
    'create': 'إنشاء',
    'delete': 'حذف',
    'search': 'بحث',
    'web': 'جلب',
    'terminal': 'الطرفية',
    'explore': 'استكشاف',
    'changes': 'التغييرات',
    'todo': 'المهام',
    'agent': 'وكيل',
    'ask': 'سؤال',
    'skill': 'مهارة',
    'message': 'رسالة',
    'task': 'مهمة',
    'taskStop': 'إيقاف المهمة',
    'sending': 'جارٍ الإرسال',
    'cua': 'استخدام الحاسوب',
    'submitResult': 'إرسال النتيجة',
    'wfQuestion': 'سؤال سير العمل',
    'wfRow': 'خطوة سير العمل',
    'wfFilling': 'جارٍ ملء الفراغ',
    'wfFilled': 'تم ملء الفراغ',
    'wfValidating': 'جارٍ التحقق من سير العمل',
    'wfScript': 'السكربت',
    'wfFeedback': 'ملاحظات المترجم',
    'wfLede':
        'لم يجتز فحص الأنواع، لذا لم يُشغَّل شيء. أُعيدت الملاحظات إلى النموذج لينقّح ويعيد التسليم.',
    'wfRule': 'القاعدة ⁨{code}⁩',
    'wfNotRun': 'لم يُشغَّل',
    'subSubmitting': 'جارٍ تسليم النتيجة',
    'subSubmitted': 'تم تسليم النتيجة',
    'subRejected': 'رُفض التسليم',
    'subStopped': 'توقف التسليم',
    'secResult': 'النتيجة المسلَّمة',
    'rqAnswering': 'جارٍ الإجابة عن السؤال',
    'rqAnswered': 'تمت الإجابة عن السؤال',
    'rqId': 'معرّف السؤال',
    'secAnswer': 'الإجابة',
    'secOutcome': 'النتيجة',
    'rqName': 'إجابة',
    'esAsking': 'جارٍ سؤال الوكيل الرئيسي',
    'esAsked': 'تم سؤال الوكيل الرئيسي',
    'secQuestion': 'السؤال',
    'secContext': 'السياق',
    'esName': 'سؤال',
    'plan': 'خطة',
    'mode': 'وضع',
    'mcpDetails': 'عرض تفاصيل الاستدعاء',
    'mcpResult': 'النتيجة',
    'mcpCopy': 'نسخ النتيجة',
    'mcpWrap': 'تبديل التفاف الأسطر',
    'mcpDesc': 'الوصف',
    'mcpParams': 'المعاملات',
    'mcp': 'MCP',
    'autoDefault': 'مهمة مجدولة',
    'autoCreated': 'تم الإنشاء',
    'autoOpen': 'الانتقال إلى المهام المجدولة',
    'schHourly': 'كل ساعة عند الدقيقة :{m}',
    'schDaily': 'يوميًا الساعة {t}',
    'schWeekdays': 'كل يوم عمل الساعة {t}',
    'schWeekly': 'أسبوعيًا يوم {d} الساعة {t}',
    'schMonthly': 'شهريًا في اليوم {d} الساعة {t}',
    'schMinutes': 'كل {n} دقيقة',
    'schHours': 'كل {n} ساعة عند الدقيقة :{m}',
    'schDays': 'كل {n} يوم الساعة {t}',
    'schWeeks': 'كل {n} أسبوع يوم {d} الساعة {t}',
    'schMonths': 'كل {n} شهر في اليوم {d} الساعة {t}',
    'schOnce': 'مرة واحدة',
    'days': 'الأحد,الاثنين,الثلاثاء,الأربعاء,الخميس,الجمعة,السبت',
    'am': 'ص',
    'pm': 'م',
    'repl': 'Node',
    'tool': 'أداة',
    'automation': 'أتمتة',
    'offpeakTitle': 'مهمة وقت الخمول',
    'offpeakQueued': 'في انتظار وقت الخمول',
    'offpeakPosition': 'الترتيب {position} في الطابور',
    'offpeakSession': 'تعمل في هذه الجلسة',
    'offpeakOpen': 'الانتقال إلى مهام وقت الخمول',
    'runsListing': 'جارٍ عرض تشغيلات سير العمل',
    'runsTitle': 'تشغيلات مسار العمل',
    // app_ar.arb:2000, :2002, :1874.
    'wfRunFetching': 'جارٍ فحص حالة مسار العمل',
    'wfRunFetched': 'حالة مسار العمل',
    'wfFallbackName': 'سكربت مسار العمل',
    // app_ar.arb:2046, :2047, :2048, :2049, :1991, :1992, :1988, :1989.
    'wfResumeResuming': 'جارٍ استئناف تشغيل مسار العمل',
    'wfResumeLabel': 'تم استئناف تشغيل مسار العمل',
    'wfResumeInBackground': 'يعمل في الخلفية',
    'wfResumeHint': 'يستمر التشغيل بمعرّف التشغيل نفسه: تُعاد الخطوات المنتهية من السجل، وتُرسل غير المنتهية من جديد. سيصل إشعار اكتمال مع المخرجات النهائية.',
    'modelsListing': 'جارٍ سرد النماذج',
    'modelsListed': 'النماذج المتاحة',
    'wfSavedListing': 'جارٍ سرد مسارات العمل المحفوظة',
    'wfSavedListed': 'مسارات العمل المحفوظة',
    'runsOne': 'تشغيل واحد',
    'runsN': '{count} تشغيلات',
    'runsNone': 'لا توجد تشغيلات بعد',
    'runsTruncated': 'تُعرض أحدث التشغيلات فقط',
    'runPending': 'قيد الانتظار',
    'runRunning': 'قيد التشغيل',
    'runCompleted': 'مكتمل',
    'runErrored': 'خطأ',
    'runStopped': 'متوقف',
    'stopUser': 'بيدك',
    'stopModel': 'بواسطة الوكيل',
    'stopProvider': 'خطأ في المزوّد',
    'stopInterrupted': 'انتهت العملية',
    'stopSuperseded': 'استُبدل',
    'thisSession': 'هذه الجلسة',
    'possiblyInterrupted': 'ربما انقطع',
    'askAsking': 'جارٍ طرح الأسئلة',
    'askAsked': 'تم السؤال',
    'askOne': 'سؤال واحد',
    'askN': '{count} أسئلة',
    'askNoAnswer': 'لم تُقدَّم إجابة',
    'askNoAnswerAuto': 'لا إجابة؛ تابع تلقائيًا',
    'workflow': 'سير عمل',
    'running': 'قيد التشغيل',
    'done': 'تم',
    'failed': 'فشل',
    'stopped': 'أُوقف',
    'pending': 'معلّق',
    'showMore': 'عرض المزيد',
    'exitCode': 'رمز الخروج ⁨{code}⁩',
    'elapsedSeconds': '{s} ث',
    'elapsedMinutes': '{m} د {s} ث',
    'showLess': 'عرض أقل',
    'copy': 'نسخ',
    'truncated': 'تم اقتطاع الناتج',
    'wfTrunc': 'تم حذف بعض التشخيصات.',
    'exit': 'الخروج',
    'timedOut': 'انتهت المهلة',
    'background': 'في الخلفية',
    'files': 'ملفات',
    'commands': 'أوامر',
    'steps': 'خطوات',
    'input': 'المدخلات',
    'output': 'الناتج',
    'error': 'خطأ',
    'permRequired': 'مطلوب إذن',
    'permAwaiting': 'بانتظار الموافقة',
    'permAllow': 'السماح',
    'permAllowD': 'السماح هذه المرة فقط',
    'permAlways': 'السماح دائماً في هذا المشروع',
    'permAlwaysD': 'لا تسأل مرة أخرى عن نفس عملية الملف',
    'permFull': 'وصول كامل',
    'permFullD': 'منح الوكيل وصولاً كاملاً دون تأكيد إضافي.',
    'permDeny': 'رفض',
    'permDenyD': 'ارفضه الآن',
    'permTell': 'أخبر النموذج بما يفعله بدلاً من ذلك...',
    'permHint': 'استخدم Tab أو الأسهم للاختيار ثم Enter للتأكيد',
    'permConfirm': 'تأكيد',
    'planView': 'عرض الخطة كاملة',
    'planCopy': 'نسخ',
    'planCopied': 'تم النسخ',
    'fetching': 'جارٍ الجلب',
    'fetch': 'جلب',
    'subagent': 'وكيل فرعي',
    'chat.toolCall.agent.fallback': 'وكيل فرعي',
    'chat.toolCall.agent.openInSidePane': 'فتح في اللوحة الجانبية',
    'skillRunning': 'جارٍ تشغيل المهارة',
    'skillRan': 'تم تشغيل المهارة',
    'todoUpdating': 'جارٍ تحديث المهام',
    'todoUpdated': 'تم تحديث المهمة',
    'emptyExplore': '0 ملفات',
    'fetch1': 'جلب',
    'fetchN': 'عمليات جلب',
    'search1': 'بحث',
    'searchN': 'عمليات بحث',
    'list1': 'قائمة',
    'listN': 'قوائم',
    'file1': 'ملف',
    'fileN': 'ملفات',
    'reading': 'جارٍ القراءة',
    'searching': 'جارٍ البحث',
    'editing': 'جارٍ التعديل',
    'writing': 'جارٍ الكتابة',
    'deleting': 'جارٍ الحذف',
    'noOutput': 'لا يوجد ناتج.',
    'awaitingApproval': 'بانتظار الموافقة',
    'showFullCommand': 'عرض الأمر كاملاً',
    'collapse': 'طيّ',
    'currentTask': 'المهمة الحالية',
    'workedFor': 'عمل لمدة {d}',
    'toolsCount': '{d} أدوات',
    'todoProgress': 'التقدم',
    'todoCompletedFold': '{d} مكتملة',
    'todoEarlierFold': '{d} سابقة',
    'todoLaterFold': '{d} لاحقة',
    'todoWaitingFold': '{d} في الانتظار',
    'workingFor': 'يعمل منذ {d}',
    'worked': 'عمل',
    'stoppedWord': 'أُوقف',
    'interrupted': 'تمت المقاطعة برسالة جديدة',
    // Our own tools (identity.dart families with no reference renderer).
    'codeSearch': 'بحث في الشيفرة',
    'codeSearching': 'جارٍ البحث في الشيفرة',
    'repoMap': 'خريطة المستودع',
    'repoMapping': 'جارٍ رسم الخريطة',
    'sessionSearch': 'بحث في الجلسات',
    'sessionSearching': 'جارٍ البحث في الجلسات',
    'sessionContext': 'سياق الجلسة',
    'recall': 'استرجاع',
    'recalling': 'جارٍ الاسترجاع',
    'doctor': 'تشخيص',
    'harness': 'المشغّل',
    'providers': 'المزوّدون',
    'browser': 'المتصفح',
    'database': 'قاعدة البيانات',
    'goal': 'الهدف',
    'noGoal': 'لا هدف محدد',
    'memory': 'الذاكرة',
    'result1': 'نتيجة',
    'resultN': 'نتائج',
    'scopeThis': 'هذه الجلسة',
    'offset': 'إزاحة',
    'allChecks': 'كل الفحوص',
  };

  /// Generated ARB catalog, including ICU plural selection. Reuse this for
  /// count-bearing messages instead of adding plural rules to the flat maps.
  /// Match t()'s supported-locale fallback: ar, otherwise en.
  ReevL10n get generated =>
      lookupReevL10n(Locale(locale == 'ar' ? 'ar' : 'en'));

  String workflowInvalidFiles(int count) =>
      generated.chatToolCallWorkflowListInvalid(count);

  String workflowSteps(int count, String done) =>
      generated.chatToolCallWorkflowCardSteps(count, done);

  /// The workflow card's other two counted strings: the compiler-feedback
  /// count in the body and the "N to fix" status label. They used to be flat
  /// two-form pairs in the maps above ("1 note" / "{count} notes"), which is
  /// wrong in Arabic the first time the count is 2 or 3 (dual and few are
  /// their own forms). Same generated catalog as the two above, so the card
  /// has one plural mechanism rather than one per message.
  String workflowFeedbackCount(int count) =>
      generated.chatToolCallWorkflowFeedbackCount(count);

  String workflowToFix(int count) => generated.chatToolCallWorkflowToFix(count);

  /// The diff preview's two counted notes ("3 lines omitted", "2 unmodified
  /// lines"). They carry a count, so they come from the generated catalog like
  /// every other counted message here: Arabic gets all six categories, not the
  /// two a flat map could hold. The texts are the host's own for these rows
  /// (app_ar.arb `git.plural.omittedLines` / `.unmodifiedLines`), so a diff in
  /// the chat and the same diff in the git pane read identically.
  ReevDiffLabels get diffLabels => ReevDiffLabels(
    truncatedLines: generated.gitPluralOmittedLines,
    unmodifiedLines: generated.gitPluralUnmodifiedLines,
  );

  String f(String id, String d) => t(id).replaceAll('{d}', d);

  /// The keys a locale defines. Test-only: the catalogs are private maps, and
  /// the coverage test needs to compare them and check every call site.
  static Set<String> keysFor(String locale) =>
      (locale == 'ar' ? _ar : _en).keys.toSet();

  /// The catalog itself for a locale. Test-only, same reason as [keysFor]:
  /// a test that only knows the keys cannot tell an Arabic entry apart from
  /// the English fallback that `t` returns when it ignores the locale.
  static Map<String, String> catalogFor(String locale) =>
      Map.unmodifiable(locale == 'ar' ? _ar : _en);

  String t(String id, [Map<String, String>? v]) {
    var s = (locale == 'ar' ? _ar : _en)[id] ?? _en[id] ?? id;
    v?.forEach((k, x) => s = s.replaceAll('{$k}', x));
    return s;
  }
}

class ToolContext {
  final String workspacePath;
  final ToolStrings l10n;
  final bool isPermissionPreview;

  /// Read-only host (a subagent side tab): cards must not offer an action
  /// that reaches into someone else's session. Local affordances (expand,
  /// collapse, copy) stay; actions that leave the card or change the session
  /// do not. Default false, so no existing caller changes.
  final bool readOnly;
  final void Function(String childId)? openChildSession;

  /// Opens a file the tool touched in the host's workspace pane. The path is
  /// passed exactly as the card carries it; the host owns the join to a root,
  /// because the pane takes an absolute path and this package knows nothing
  /// about where the session runs.
  final void Function(String path)? openFile;
  const ToolContext({
    this.workspacePath = '',
    this.l10n = const ToolStrings('en'),
    this.isPermissionPreview = false,
    this.readOnly = false,
    this.openChildSession,
    this.openFile,
  });

  /// `openChildSession` as the card should see it: null in a read-only host,
  /// so a card can never offer a jump that the pane cannot honour.
  void Function(String childId)? get openChildSessionIfAllowed =>
      readOnly ? null : openChildSession;

  /// `openFile` as the card should see it: null in a read-only host, so a card
  /// never offers a jump the pane cannot honour.
  void Function(String path)? get openFileIfAllowed => readOnly ? null : openFile;
}

enum BodyKind {
  sections,
  none,
  text,
  code,
  diff,
  todo,
  table,
  keyValue,
  children,
  execute,
  mcp,
  runs,
  offpeak,
}

/// Immutable description every card produces. Pure data so cards are unit-testable.
class ToolCardSpec {
  final IconData? icon;
  final String kindLabel;
  final String? kindDetail;

  /// One of [subagentColorCycle]'s names, when the kind detail is an agent
  /// name that carries the agent's identity colour. The widget resolves it to
  /// a shade for the ambient brightness; the builder stays colour-free.
  final String? kindDetailTint;
  final String primaryText;
  final String? secondaryText;

  /// Words that have to be readable while the card is CLOSED - a prompt that
  /// expired with no answer, say. The reference's own mechanism for "nobody
  /// answered" is the collapsed summary (ask-question.tsx:26-33 and :74-82 put
  /// chat.askQuestion.noAnswerProvided in the closed row's secondary text), and
  /// it is a line of text rather than a status word because the status
  /// vocabulary there is denied/failed and an expired prompt is neither.
  ///
  /// It is drawn under the summary row, inside the card, so it survives the
  /// card being closed; a group echoes it on its own closed row
  /// (widgets.dart's ToolGroupCard) because a closed group builds no children.
  final String? noteText;

  /// Key for that line, so a host that pins one row's note can find it.
  final Key? noteKey;
  final String? diffCount; // e.g. "+3 -1"
  final CardStatus status;
  final String statusLabel;

  /// The failure word's copy action, from the reference's own keys
  /// (ToolLayout.tsx:279-284 @82a618d4, chat.toolCall.copyError / .copyError.copied).
  /// The error text lives in the tooltip, never in the word itself (:241-290).
  final String copyErrorLabel;
  final String copyErrorCopiedLabel;
  final BodyKind bodyKind;
  final String? bodyText;
  final String? errorText;
  final bool truncated;

  /// Size of the WHOLE output when the host said it, for the truncated note.
  /// A bounded body with no total reads exactly like a short one: "Output
  /// truncated" alone cannot tell 4 KB of 4 KB from 4 KB of 900 KB. The
  /// reference keeps the two together - execution-output-preview.ts carries
  /// `text` (bounded, 4096 chars) next to `totalBytes` and `totalLines` - and
  /// the host already sends them on the bash result meta
  /// (agent-tools/src/bash.rs:725 `stdoutTruncated` / `stdoutBytes`, where
  /// `stdoutBytes` is what the command produced, not what was kept).
  final int? truncatedBytes;
  final bool autoOpen;
  final bool autoCollapseOnComplete;
  final bool forceLtr; // commands/paths stay LTR in RTL layout
  final List<Object?> bodyData; // todo items, diff hunks, table rows
  final String? summaryActionId; // e.g. open child session id
  final bool canToggle; // Read/Search cards have no body in the original

  /// Every card starts closed now (widgets.dart's _openByDefault, the
  /// reference's rule), so this no longer changes what a card does. It is kept
  /// because Read and Search still name it and a test pins them naming it;
  /// removing it is a separate call, not a side effect of the default flip.
  final bool collapseByDefault;
  final bool hideSecondaryWhenOpen;
  final bool secondaryMono;

  /// The primary is an identifier (a run id), not prose: draw it in the mono
  /// face the way the reference's `<code>` and `font-mono` do.
  final bool primaryMono;

  /// ToolLayout.tsx:97 @82a618d4,118: the layout draws a status word when the renderer
  /// asks for one (`showStatusLabel`) or the row failed (`showFailureStatus`),
  /// and only when there is a label to draw. Five renderers pass the first
  /// (send-message, respond-to-coordinator, task-stop, task-output,
  /// resume-workflow-run) and execute passes the second.
  final bool showStatusLabel;
  final IconData? statusIndicator;
  final bool
      showFailureStatus; // 'Failed' word with error tooltip, only when failed
  final bool isRunning;

  /// Epoch ms the call started, when the wire carried one (v4_bridge.rs:650-652
  /// puts `startedAt` on a tool row and falls back to the event time). A
  /// running card draws the elapsed time from it, because "Running" alone is
  /// the same word for a call that is working and one that will never answer.
  final int? startedAt;
  final bool
      separator; // '·' between kind label and summary (Explore/Agent/MCP)
  final bool fileChip; // Read: language/file icon before the file name

  /// The one file this row acted on, as the tool named it (Read, Edit, Write,
  /// ApplyPatch). Null for a row that names no file. The host decides whether
  /// and where it opens; the card only says which file it was.
  final String? filePath;

  /// Automation tail card data (CronCreate/CronUpdate). ToolCard draws the
  /// existing AutomationCard from these, so the card renders whichever way the
  /// host builds the row - through ToolRowList or a bare ToolCard.
  final String? automationTitle;
  final String? automationCron;
  final String? automationRuleUnit;
  final int? automationRuleInterval;
  final bool? automationRecurring;
  final String? primaryTag; // pill after the primary text (CUA action target)
  final String? expandedPrimaryText; // shown instead of primaryText when open

  /// Reference OffPeakCreateTaskCard replaces the row entirely: no summary
  /// line, no header, no chevron - the body is the card.
  final bool rowless;

  const ToolCardSpec({
    this.icon,
    required this.kindLabel,
    this.kindDetail,
    this.kindDetailTint,
    this.primaryText = '',
    this.secondaryText,
    this.noteText,
    this.noteKey,
    this.diffCount,
    required this.status,
    required this.statusLabel,
    this.copyErrorLabel = '',
    this.copyErrorCopiedLabel = '',
    this.bodyKind = BodyKind.none,
    this.bodyText,
    this.errorText,
    this.truncated = false,
    this.truncatedBytes,
    this.autoOpen = false,
    this.autoCollapseOnComplete = false,
    this.forceLtr = true,
    this.bodyData = const [],
    this.summaryActionId,
    this.filePath,
    this.canToggle = true,
    this.collapseByDefault = false,
    this.hideSecondaryWhenOpen = false,
    this.secondaryMono = false,
    this.primaryMono = false,
    this.showStatusLabel = false,
    this.statusIndicator,
    this.showFailureStatus = false,
    this.isRunning = false,
    this.startedAt,
    this.expandedPrimaryText,
    this.primaryTag,
    this.separator = false,
    this.fileChip = false,
    this.automationTitle,
    this.automationCron,
    this.automationRuleUnit,
    this.automationRuleInterval,
    this.automationRecurring,
    this.rowless = false,
  });

  /// A copy carrying a closed-card note. A full copyWith over forty fields would
  /// be a second place to forget a field; this is the one thing a host needs to
  /// add to a spec its own builders did not know about.
  ToolCardSpec withNote(String text, {Key? key}) => ToolCardSpec(
        icon: icon,
        kindLabel: kindLabel,
        kindDetail: kindDetail,
        kindDetailTint: kindDetailTint,
        primaryText: primaryText,
        secondaryText: secondaryText,
        noteText: text,
        noteKey: key,
        diffCount: diffCount,
        status: status,
        statusLabel: statusLabel,
        copyErrorLabel: copyErrorLabel,
        copyErrorCopiedLabel: copyErrorCopiedLabel,
        bodyKind: bodyKind,
        bodyText: bodyText,
        errorText: errorText,
        truncated: truncated,
        truncatedBytes: truncatedBytes,
        autoOpen: autoOpen,
        autoCollapseOnComplete: autoCollapseOnComplete,
        forceLtr: forceLtr,
        bodyData: bodyData,
        summaryActionId: summaryActionId,
        filePath: filePath,
        canToggle: canToggle,
        collapseByDefault: collapseByDefault,
        hideSecondaryWhenOpen: hideSecondaryWhenOpen,
        secondaryMono: secondaryMono,
        primaryMono: primaryMono,
        showStatusLabel: showStatusLabel,
        statusIndicator: statusIndicator,
        showFailureStatus: showFailureStatus,
        isRunning: isRunning,
        startedAt: startedAt,
        expandedPrimaryText: expandedPrimaryText,
        primaryTag: primaryTag,
        separator: separator,
        fileChip: fileChip,
        automationTitle: automationTitle,
        automationCron: automationCron,
        automationRuleUnit: automationRuleUnit,
        automationRuleInterval: automationRuleInterval,
        automationRecurring: automationRecurring,
        rowless: rowless,
      );

  /// The truncated note: the approved word alone, or the word plus the true
  /// size of the output when the host sent one. No new words in either
  /// language - `truncated` is already approved in en and ar, and the size is
  /// a number with a unit symbol.
  String truncatedNote(ToolStrings l) {
    final b = truncatedBytes;
    if (b == null || b <= 0) return l.t('truncated');
    return '${l.t('truncated')} \u00b7 ${formatByteCount(b)}';
  }

  bool get hasBody =>
      canToggle &&
      (bodyKind == BodyKind.execute ||
          (bodyKind == BodyKind.sections && bodyData.isNotEmpty) ||
          bodyKind == BodyKind.mcp ||
          (bodyKind != BodyKind.none &&
              (bodyText?.isNotEmpty == true || bodyData.isNotEmpty)));
}
