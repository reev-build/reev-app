import 'package:flutter/widgets.dart';
import 'model.dart';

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
    'task': 'Task output', 'taskStop': 'Stop task', 'sending': 'Sending',
    'goal': 'Goal',
    'plan': 'Plan',
    'mode': 'Mode',
    'mcpDetails': 'View call details', 'mcpResult': 'Result', 'mcpCopy': 'Copy result', 'mcpWrap': 'Toggle line wrapping',
    'mcpDesc': 'Description', 'mcpParams': 'Parameters',
    'mcp': 'MCP',
    'autoDefault': 'Scheduled task', 'autoCreated': 'Created', 'autoOpen': 'Go to scheduled tasks',
    'opDefault': 'Idle-time task', 'opQueued': 'Queued for idle-time compute', 'opQueuedAt': '#{n} in queue',
    'opHint': 'Runs in this session', 'opOpen': 'Go to idle-time tasks',
    'schHourly': 'Every hour at :{m}', 'schDaily': 'Daily at {t}', 'schWeekdays': 'Every weekday at {t}',
    'schWeekly': 'Weekly on {d} at {t}', 'schMonthly': 'Monthly on day {d} at {t}',
    'schMinutes': 'Every {n} minutes', 'schHours': 'Every {n} hours at :{m}', 'schDays': 'Every {n} days at {t}',
    'schWeeks': 'Every {n} weeks on {d} at {t}', 'schMonths': 'Every {n} months on day {d} at {t}',
    'schOnce': 'One-time',
    'days': 'Sun,Mon,Tue,Wed,Thu,Fri,Sat', 'am': 'AM', 'pm': 'PM',
    'repl': 'Node.js',
    'session': 'Session context',
    'tool': 'Tool',
    'automation': 'Automation',
    'workflow': 'Workflow',
    'running': 'Running',
    'done': 'Done',
    'failed': 'Failed',
    'stopped': 'Stopped',
    'pending': 'Pending',
    'showMore': 'Show more',
    'showLess': 'Show less',
    'copy': 'Copy',
    'truncated': 'Output truncated',
    'exit': 'Exit',
    'timedOut': 'Timed out',
    'background': 'Background',
    'files': 'files',
    'commands': 'commands',
    'steps': 'steps',
    'input': 'Input',
    'output': 'Output',
    'error': 'Error',
    'permRequired': 'Permission required', 'permAwaiting': 'Awaiting approval',
    'permAllow': 'Allow', 'permAllowD': 'Allow only this time',
    'permAlways': 'Always allow in this project', 'permAlwaysD': 'Do not ask again for the same file operation',
    'permFull': 'Full access', 'permFullD': 'Grant the agent full access without further confirmation.',
    'permDeny': 'Deny', 'permDenyD': 'Reject it for now', 'permTell': 'Tell the model what to do instead...',
    'permHint': 'Use Tab / arrow keys to choose, then press Enter to confirm', 'permConfirm': 'Confirm', 'planView': 'View full plan', 'planCopy': 'Copy', 'planCopied': 'Copied',
    'fetching': 'Fetching', 'fetch': 'Fetch', 'subagent': 'SubAgent', 'asking': 'Asking questions',
    'asked': 'Asked', 'questionsCount': '{d} questions', 'noAnswer': 'No answer provided',
    'skillRunning': 'Running skill', 'skillRan': 'Ran skill', 'todoUpdating': 'Updating todos',
    'todoUpdated': 'Updated todo', 'emptyExplore': '0 files',
    'fetch1': 'fetch', 'fetchN': 'fetches', 'search1': 'search', 'searchN': 'searches',
    'list1': 'list', 'listN': 'lists', 'file1': 'file', 'fileN': 'files',
    'reading': 'Reading', 'searching': 'Searching', 'editing': 'Editing', 'writing': 'Writing',
    'deleting': 'Deleting', 'noOutput': 'No output.', 'showFullCommand': 'Show full command',
    'collapse': 'Collapse', 'currentTask': 'Current task', 'workedFor': 'Worked for {d}',
    'workingFor': 'Working for {d}', 'toolsCount': '{d} tools', 'todoProgress': 'Progress', 'todoCompletedFold': '{d} completed', 'todoEarlierFold': '{d} earlier', 'todoLaterFold': '{d} later', 'todoWaitingFold': '{d} waiting', 'worked': 'Worked', 'stoppedWord': 'Stopped',
    'interrupted': 'Interrupted by a new message',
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
    'goal': 'هدف',
    'plan': 'خطة',
    'mode': 'وضع',
    'mcpDetails': 'عرض تفاصيل الاستدعاء', 'mcpResult': 'النتيجة', 'mcpCopy': 'نسخ النتيجة', 'mcpWrap': 'تبديل التفاف الأسطر',
    'mcpDesc': 'الوصف', 'mcpParams': 'المعاملات',
    'mcp': 'MCP',
    'autoDefault': 'مهمة مجدولة', 'autoCreated': 'تم الإنشاء', 'autoOpen': 'الانتقال إلى المهام المجدولة',
    'opDefault': 'مهمة وقت الخمول', 'opQueued': 'في قائمة الانتظار لوقت الخمول', 'opQueuedAt': 'رقم {n} في الانتظار',
    'opHint': 'تعمل في هذه الجلسة', 'opOpen': 'الانتقال إلى مهام وقت الخمول',
    'schHourly': 'كل ساعة عند الدقيقة :{m}', 'schDaily': 'يوميًا الساعة {t}', 'schWeekdays': 'كل يوم عمل الساعة {t}',
    'schWeekly': 'أسبوعيًا يوم {d} الساعة {t}', 'schMonthly': 'شهريًا في اليوم {d} الساعة {t}',
    'schMinutes': 'كل {n} دقيقة', 'schHours': 'كل {n} ساعة عند الدقيقة :{m}', 'schDays': 'كل {n} يوم الساعة {t}',
    'schWeeks': 'كل {n} أسبوع يوم {d} الساعة {t}', 'schMonths': 'كل {n} شهر في اليوم {d} الساعة {t}',
    'schOnce': 'مرة واحدة',
    'days': 'الأحد,الاثنين,الثلاثاء,الأربعاء,الخميس,الجمعة,السبت', 'am': 'ص', 'pm': 'م',
    'repl': 'Node',
    'session': 'سياق',
    'tool': 'أداة',
    'automation': 'أتمتة',
    'workflow': 'سير عمل',
    'running': 'قيد التشغيل',
    'done': 'تم',
    'failed': 'فشل',
    'stopped': 'أُوقف',
    'pending': 'معلّق',
    'showMore': 'عرض المزيد',
    'showLess': 'عرض أقل',
    'copy': 'نسخ',
    'truncated': 'تم اقتطاع الناتج',
    'exit': 'الخروج',
    'timedOut': 'انتهت المهلة',
    'background': 'في الخلفية',
    'files': 'ملفات',
    'commands': 'أوامر',
    'steps': 'خطوات',
    'input': 'المدخلات',
    'output': 'الناتج',
    'error': 'خطأ',
    'permRequired': 'مطلوب إذن', 'permAwaiting': 'بانتظار الموافقة',
    'permAllow': 'السماح', 'permAllowD': 'السماح هذه المرة فقط',
    'permAlways': 'السماح دائماً في هذا المشروع', 'permAlwaysD': 'لا تسأل مرة أخرى عن نفس عملية الملف',
    'permFull': 'وصول كامل', 'permFullD': 'منح الوكيل وصولاً كاملاً دون تأكيد إضافي.',
    'permDeny': 'رفض', 'permDenyD': 'ارفضه الآن', 'permTell': 'أخبر النموذج بما يفعله بدلاً من ذلك...',
    'permHint': 'استخدم Tab أو الأسهم للاختيار ثم Enter للتأكيد', 'permConfirm': 'تأكيد', 'planView': 'عرض الخطة كاملة', 'planCopy': 'نسخ', 'planCopied': 'تم النسخ',
    'fetching': 'جارٍ الجلب', 'fetch': 'جلب', 'subagent': 'وكيل فرعي', 'asking': 'جارٍ طرح الأسئلة',
    'asked': 'تم السؤال', 'questionsCount': '{d} أسئلة', 'noAnswer': 'لا توجد إجابة',
    'skillRunning': 'جارٍ تشغيل المهارة', 'skillRan': 'تم تشغيل المهارة', 'todoUpdating': 'جارٍ تحديث المهام',
    'todoUpdated': 'تم تحديث المهمة', 'emptyExplore': '0 ملفات',
    'fetch1': 'جلب', 'fetchN': 'عمليات جلب', 'search1': 'بحث', 'searchN': 'عمليات بحث',
    'list1': 'قائمة', 'listN': 'قوائم', 'file1': 'ملف', 'fileN': 'ملفات',
    'reading': 'جارٍ القراءة', 'searching': 'جارٍ البحث', 'editing': 'جارٍ التعديل',
    'writing': 'جارٍ الكتابة', 'deleting': 'جارٍ الحذف', 'noOutput': 'لا يوجد ناتج.',
    'showFullCommand': 'عرض الأمر كاملاً', 'collapse': 'طيّ', 'currentTask': 'المهمة الحالية',
    'workedFor': 'عمل لمدة {d}', 'toolsCount': '{d} أدوات', 'todoProgress': 'التقدم', 'todoCompletedFold': '{d} مكتملة', 'todoEarlierFold': '{d} سابقة', 'todoLaterFold': '{d} لاحقة', 'todoWaitingFold': '{d} في الانتظار', 'workingFor': 'يعمل لمدة {d}', 'worked': 'عمل',
    'stoppedWord': 'أُوقف', 'interrupted': 'تمت المقاطعة برسالة جديدة',
  };
  String f(String id, String d) => t(id).replaceAll('{d}', d);
  String t(String id) => (locale == 'ar' ? _ar : _en)[id] ?? _en[id] ?? id;
}

class ToolContext {
  final String workspacePath;
  final ToolStrings l10n;
  final bool isPermissionPreview;
  final void Function(String childId)? openChildSession;
  const ToolContext({
    this.workspacePath = '',
    this.l10n = const ToolStrings('en'),
    this.isPermissionPreview = false,
    this.openChildSession,
  });
}

enum BodyKind { questions, none, text, code, diff, todo, table, keyValue, children, execute, mcp, workflowRun, workflowRuns, workflowCreate, snippet, resolveQuestion, savedWorkflows, cuaDetails }

/// Immutable description every card produces. Pure data so cards are unit-testable.
class ToolCardSpec {
  final IconData? icon;
  final String kindLabel;
  final String? kindDetail;
  final String primaryText;
  final String? secondaryText;
  final String? diffCount; // e.g. "+3 -1"
  final CardStatus status;
  final String statusLabel;
  final BodyKind bodyKind;
  final String? bodyText;
  final String? errorText;
  final bool truncated;
  final bool autoOpen;
  final bool autoCollapseOnComplete;
  final bool forceLtr; // commands/paths stay LTR in RTL layout
  final List<Object?> bodyData; // todo items, diff hunks, table rows
  final String? summaryActionId; // e.g. open child session id
  final bool canToggle; // Read/Search cards have no body in the original
  final bool hideSecondaryWhenOpen;
  final bool secondaryMono;
  final bool showFailureStatus; // 'Failed' word with error tooltip, only when failed
  final bool isRunning;
  final List<String> questions; // ask-question body
  final bool separator; // '·' between kind label and summary (Explore/Agent/MCP)
  final bool fileChip; // Read: language/file icon before the file name
  final String? expandedPrimaryText; // shown instead of primaryText when open

  const ToolCardSpec({
    this.icon,
    required this.kindLabel,
    this.kindDetail,
    this.primaryText = '',
    this.secondaryText,
    this.diffCount,
    required this.status,
    required this.statusLabel,
    this.bodyKind = BodyKind.none,
    this.bodyText,
    this.errorText,
    this.truncated = false,
    this.autoOpen = false,
    this.autoCollapseOnComplete = false,
    this.forceLtr = true,
    this.bodyData = const [],
    this.summaryActionId,
    this.canToggle = true,
    this.hideSecondaryWhenOpen = false,
    this.secondaryMono = false,
    this.showFailureStatus = false,
    this.isRunning = false,
    this.questions = const [],
    this.expandedPrimaryText,
    this.separator = false,
    this.fileChip = false,
  });

  bool get hasBody =>
      canToggle &&
      (bodyKind == BodyKind.execute ||
          bodyKind == BodyKind.mcp ||
          bodyKind == BodyKind.questions ||
          (bodyKind != BodyKind.none &&
              (bodyText?.isNotEmpty == true || bodyData.isNotEmpty)));
}

extension ToolCardSpecQuestions on ToolCardSpec {
  ToolCardSpec withQuestions(List<String> q) => ToolCardSpec(
        icon: icon,
        kindLabel: kindLabel,
        kindDetail: kindDetail,
        primaryText: primaryText,
        secondaryText: secondaryText,
        diffCount: diffCount,
        status: status,
        statusLabel: statusLabel,
        bodyKind: bodyKind,
        bodyText: bodyText,
        bodyData: bodyData,
        errorText: errorText,
        truncated: truncated,
        autoOpen: autoOpen,
        autoCollapseOnComplete: autoCollapseOnComplete,
        forceLtr: forceLtr,
        summaryActionId: summaryActionId,
        canToggle: canToggle,
        hideSecondaryWhenOpen: hideSecondaryWhenOpen,
        secondaryMono: secondaryMono,
        showFailureStatus: showFailureStatus,
        isRunning: isRunning,
        questions: q,
        expandedPrimaryText: expandedPrimaryText,
        separator: separator,
        fileChip: fileChip,
      );
}
