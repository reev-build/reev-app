import 'dart:convert';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'theme.dart';

// ---- formatting (workflowObservationFormat.ts, same output) ----

String formatWorkflowTokenCount(num v) {
  String trim(String s) => s.endsWith('.0') ? s.substring(0, s.length - 2) : s;
  final a = v.abs();
  if (a < 1000) return '${v.round()}';
  if (a < 1000000) return '${trim((v / 1000).toStringAsFixed(1))}k';
  return '${trim((v / 1000000).toStringAsFixed(1))}M';
}

String formatWorkflowDuration(num ms, [String lang = 'en']) {
  final t = ms > 0 ? ms.toInt() : 0;
  String p(int n) => n.toString().padLeft(2, '0');
  final ar = lang == 'ar';
  final u = ar
      ? {'s': ' ث', 'm': ' د', 'h': ' س', 'd': ' ي'}
      : {'s': 's', 'm': 'm', 'h': 'h', 'd': 'd'};
  String out;
  if (t < 60000) {
    out = '${t ~/ 1000}${u['s']}';
  } else if (t < 3600000) {
    out = '${t ~/ 60000}${u['m']} ${p((t % 60000) ~/ 1000)}${u['s']}';
  } else if (t < 86400000) {
    out = '${t ~/ 3600000}${u['h']} ${p((t % 3600000) ~/ 60000)}${u['m']}';
  } else {
    out = '${t ~/ 86400000}${u['d']} ${(t % 86400000) ~/ 3600000}${u['h']}';
  }
  // LTR island: digits and unit keep their order inside an RTL sentence.
  return out;
}

/// Ages are measured against the snapshot time, never DateTime.now().
String? formatWorkflowAge(num? generatedAt, num? at, [String lang = 'en']) =>
    generatedAt == null || at == null
        ? null
        : formatWorkflowDuration(generatedAt - at, lang);

// ---- strings ----

const _en = {
  'lr.listing': 'Listing workflow runs', 'lr.listed': 'Workflow runs', 'lr.count': '{count} runs',
  'lr.countOne': '{count} run', 'lr.empty': 'No workflow runs yet', 'lr.truncated': 'Showing the most recent runs only',
  'lr.own': 'this session', 'lr.interrupted': 'possibly interrupted',
  'sv.saving': 'Saving workflow', 'sv.saved': 'Saved workflow', 'sv.overwrite': 'overwrite',
  'sv.global': 'Global', 'sv.scope': 'Scope', 'sv.scopeProject': 'Project',
  'sv.scopeGlobal': 'Global · visible from every project', 'sv.path': 'Path', 'sv.whenToUse': 'When to use',
  'sv.hidesGlobal': 'A global workflow with this name will be hidden by this one',
  'sv.hiddenByProject': 'This project already has a workflow with this name, which will hide this one here',
  'rr.resuming': 'Resuming workflow run', 'rr.label': 'Workflow run resumed', 'rr.bg': 'Running in background',
  'fetching': 'Checking workflow status',
  'fetched': 'Workflow status',
  'fallbackName': 'Workflow script',
  'steps': '{done}/{total} steps',
  'runningNodes': '{count} running nodes',
  'tokens': '{tokens} tokens',
  'age': '{age} ago',
  'interrupted': 'This session cannot confirm this run is still alive: it may have been interrupted.',
  'truncated': 'Some rows were left off this card.',
  'questionsUnknown':
      "This session cannot see this run's pending questions. Resuming the run re-asks whatever a subagent still needs.",
  'ph.done': 'done', 'ph.current': 'current', 'ph.ahead': 'ahead', 'ph.unfinished': 'unfinished',
  'ph.rounds': '{count} rounds', 'ph.roundsOne': '{count} round', 'ph.settled': '{count} settled',
  'ph.running': '{count} running', 'ph.unfinishedN': '{count} unfinished', 'ph.soFar': '{duration} so far',
  'sa.idle': 'idle', 'sa.executing': 'executing', 'sa.waiting': 'waiting', 'sa.parked': 'parked',
  'sa.done': 'done', 'sa.failed': 'failed', 'sa.unfinished': 'unfinished',
  'sa.phase': 'phase {name}', 'sa.parkedOn': 'on question {qid}', 'sa.waitingSlot': 'waiting for a slot',
  'sa.waitingBackoff': 'in backoff', 'sa.waitedFor': 'for {age}', 'sa.retryIn': 'retry in {duration}',
  'sa.inFlightAtStop': 'was in flight at the stop', 'sa.onStep': '{age} on this step', 'sa.turn': 'turn {count}',
  'sa.toolCalls': '{count} tool calls', 'sa.toolCallsOne': '{count} tool call', 'sa.lastTool': 'last {name}',
  'sa.steps': '{count} steps', 'sa.stepsOne': '{count} step', 'sa.stepsFailed': '{count} failed',
  'sa.task': 'task: {task}',
  'h.lastProgress': 'last progress {age} ago', 'h.concurrency': 'concurrency {effective}/{cap}',
  'h.since': 'since {age} ago', 'h.stalled': 'stalled since {age} ago', 'h.stalledNoClock': 'stalled',
  'h.notStalled': 'not stalled', 'h.failures': '{count} consecutive failures',
  'h.failuresOne': '{count} consecutive failure', 'h.cached': '{count} cached steps',
  'h.cachedOne': '{count} cached step',
  'h.leftover': 'The {count} steps below marked running are leftovers of the exited process, not live work.',
  'h.leftoverOne': 'The step below marked running is a leftover of the exited process, not live work.',
  'st.pending': 'Pending', 'st.running': 'Running', 'st.completed': 'Completed', 'st.errored': 'Errored',
  'st.stopped': 'Stopped',
  'stop.user': 'by you', 'stop.model': 'by the agent', 'stop.provider': 'model error',
  'stop.interrupted': 'process exited', 'stop.superseded': 'superseded',
  // create / amend / fill-hole workflow card
  'cw.fallbackName': 'Workflow script',
  'cw.writing': 'Writing workflow', 'cw.revising': 'Revising workflow', 'cw.draft': 'Workflow draft',
  'cw.awaiting': 'Awaiting workflow confirmation', 'cw.running': 'Validating workflow', 'cw.ran': 'Workflow',
  'cwa.writing': 'Amending workflow', 'cwa.revising': 'Revising amendment', 'cwa.draft': 'Amendment draft',
  'cwa.awaiting': 'Awaiting amendment confirmation', 'cwa.ran': 'Workflow amendment',
  'cwh.writing': 'Filling hole', 'cwh.revising': 'Revising hole fill', 'cwh.draft': 'Hole draft',
  'cwh.awaiting': 'Hole fill awaiting confirmation', 'cwh.ran': 'Hole fill',
  'cw.compiled': 'compiled', 'cw.draftOrdinal': 'draft {ordinal}',
  'cw.toFix': '{count} to fix', 'cw.notRun': 'not run',
  'cw.noScript': 'No workflow script provided.',
  'cw.graphTruncated': 'Graph too large — some participants were omitted.',
  'cw.showScript': 'Show full script', 'cw.hideScript': 'Hide full script',
  'cw.savedBadge': 'Saved workflow', 'cw.scopeProject': 'project', 'cw.scopeGlobal': 'Global',
  'cw.amends': 'Amends run', 'cw.scriptUnchanged': 'script unchanged',
  'dg.feedback': 'Compiler feedback',
  'dg.lede': 'Typecheck did not pass, so nothing ran. The feedback went back to the model to revise and resubmit.',
  'dg.ledeSaved': 'The saved workflow file did not pass typecheck, so nothing ran. The feedback went back to the model to fix the file or save a corrected version.',
  'dg.count': '{count} notes', 'dg.countOne': '{count} note', 'dg.rule': 'rule {code}',
  'dg.truncated': 'Some diagnostics were omitted.',
  // eval-workflow-snippet
  'sn.validating': 'Running workflow snippet', 'sn.ran': 'Workflow snippet',
  'sn.code': 'Code', 'sn.logs': 'Logs', 'sn.response': 'Return value',
  // resolve-workflow-question
  'rq.answering': 'Answering question', 'rq.answered': 'Answered question',
  'rq.qid': 'Question ID', 'rq.answer': 'Answer', 'rq.outcome': 'Outcome', 'rq.fallback': 'Answer',
  // list-saved-workflows
  'lw.listing': 'Listing saved workflows', 'lw.listed': 'Saved workflows',
  'lw.count': '{count} workflows', 'lw.countOne': '{count} workflow',
  'lw.empty': 'No saved workflows in this project',
  'lw.invalid': '{count} files could not be read', 'lw.invalidOne': '{count} file could not be read',
  // settings change (concurrency retune)
  'sc.kind': 'Settings changed', 'sc.limit': 'at most {n} at once', 'sc.limitDefault': 'limit back to the default',
};
const _ar = {
  'lr.listing': 'جارٍ عرض تشغيلات سير العمل', 'lr.listed': 'تشغيلات سير العمل', 'lr.count': '{count} تشغيلات',
  'lr.countOne': 'تشغيل واحد', 'lr.empty': 'لا توجد تشغيلات بعد', 'lr.truncated': 'عرض أحدث التشغيلات فقط',
  'lr.own': 'هذه الجلسة', 'lr.interrupted': 'ربما توقف',
  'sv.saving': 'جارٍ حفظ سير العمل', 'sv.saved': 'تم حفظ سير العمل', 'sv.overwrite': 'استبدال',
  'sv.global': 'عام', 'sv.scope': 'النطاق', 'sv.scopeProject': 'المشروع',
  'sv.scopeGlobal': 'عام · ظاهر في كل المشاريع', 'sv.path': 'المسار', 'sv.whenToUse': 'متى يُستخدم',
  'sv.hidesGlobal': 'سيُخفي هذا الإصدار سير عمل عامًا بنفس الاسم',
  'sv.hiddenByProject': 'هذا المشروع فيه سير عمل بنفس الاسم وسيُخفي هذا الإصدار هنا',
  'rr.resuming': 'جارٍ استئناف تشغيل سير العمل', 'rr.label': 'تم استئناف تشغيل سير العمل', 'rr.bg': 'يعمل في الخلفية',
  'fetching': 'جارٍ فحص حالة سير العمل',
  'fetched': 'حالة سير العمل',
  'fallbackName': 'سكربت سير العمل',
  'steps': '{done}/{total} خطوات',
  'runningNodes': '{count} عقد قيد التشغيل',
  'tokens': '{tokens} رمز',
  'age': 'منذ {age}',
  'interrupted': 'لا تستطيع هذه الجلسة تأكيد أن هذا التشغيل ما زال حيًا، ربما توقف.',
  'truncated': 'تم حذف بعض الصفوف من هذه البطاقة.',
  'questionsUnknown':
      'لا ترى هذه الجلسة الأسئلة المعلقة لهذا التشغيل. استئناف التشغيل يعيد طرح ما يحتاجه أي وكيل فرعي.',
  'ph.done': 'تم', 'ph.current': 'الحالية', 'ph.ahead': 'قادمة', 'ph.unfinished': 'غير مكتملة',
  'ph.rounds': '{count} جولات', 'ph.roundsOne': '{count} جولة', 'ph.settled': '{count} منتهية',
  'ph.running': '{count} قيد التشغيل', 'ph.unfinishedN': '{count} غير مكتملة', 'ph.soFar': '{duration} حتى الآن',
  'sa.idle': 'خامل', 'sa.executing': 'ينفذ', 'sa.waiting': 'ينتظر', 'sa.parked': 'متوقف',
  'sa.done': 'تم', 'sa.failed': 'فشل', 'sa.unfinished': 'غير مكتمل',
  'sa.phase': 'المرحلة {name}', 'sa.parkedOn': 'عند السؤال {qid}', 'sa.waitingSlot': 'ينتظر مكانًا',
  'sa.waitingBackoff': 'في التراجع', 'sa.waitedFor': 'لمدة {age}', 'sa.retryIn': 'إعادة المحاولة بعد {duration}',
  'sa.inFlightAtStop': 'كان قيد التنفيذ عند التوقف', 'sa.onStep': '{age} على هذه الخطوة', 'sa.turn': 'الدور {count}',
  'sa.toolCalls': '{count} استدعاءات أدوات', 'sa.toolCallsOne': 'استدعاء أداة واحد', 'sa.lastTool': 'آخر أداة {name}',
  'sa.steps': '{count} خطوات', 'sa.stepsOne': 'خطوة واحدة', 'sa.stepsFailed': '{count} فشلت',
  'sa.task': 'المهمة: {task}',
  'h.lastProgress': 'آخر تقدم منذ {age}', 'h.concurrency': 'التزامن {effective}/{cap}',
  'h.since': 'منذ {age}', 'h.stalled': 'متعطل منذ {age}', 'h.stalledNoClock': 'متعطل',
  'h.notStalled': 'غير متعطل', 'h.failures': '{count} إخفاقات متتالية',
  'h.failuresOne': 'إخفاق متتالٍ واحد', 'h.cached': '{count} خطوات مخزنة',
  'h.cachedOne': 'خطوة واحدة مخزنة',
  'h.leftover': 'الخطوات الـ{count} أدناه المعلّمة قيد التشغيل بقايا من عملية انتهت، وليست عملًا حيًا.',
  'h.leftoverOne': 'الخطوة أدناه المعلّمة قيد التشغيل بقية من عملية انتهت، وليست عملًا حيًا.',
  'st.pending': 'قيد الانتظار', 'st.running': 'قيد التشغيل', 'st.completed': 'مكتمل', 'st.errored': 'خطأ',
  'st.stopped': 'متوقف',
  'stop.user': 'بواسطتك', 'stop.model': 'بواسطة الوكيل', 'stop.provider': 'خطأ في النموذج',
  'stop.interrupted': 'انتهت العملية', 'stop.superseded': 'تم استبداله',

  'cw.fallbackName': 'نص سير العمل',
  'cw.writing': 'جارٍ كتابة سير العمل', 'cw.revising': 'جارٍ تعديل سير العمل', 'cw.draft': 'مسودة سير عمل',
  'cw.awaiting': 'بانتظار تأكيد سير العمل', 'cw.running': 'جارٍ التحقق من سير العمل', 'cw.ran': 'سير عمل',
  'cwa.writing': 'جارٍ تعديل سير العمل', 'cwa.revising': 'جارٍ مراجعة التعديل', 'cwa.draft': 'مسودة تعديل',
  'cwa.awaiting': 'بانتظار تأكيد التعديل', 'cwa.ran': 'تعديل سير عمل',
  'cwh.writing': 'جارٍ ملء الفراغ', 'cwh.revising': 'جارٍ مراجعة ملء الفراغ', 'cwh.draft': 'مسودة فراغ',
  'cwh.awaiting': 'ملء الفراغ بانتظار التأكيد', 'cwh.ran': 'ملء فراغ',
  'cw.compiled': 'تم التحقق', 'cw.draftOrdinal': 'المسودة {ordinal}',
  'cw.toFix': '{count} بانتظار الإصلاح', 'cw.notRun': 'لم يعمل',
  'cw.noScript': 'لم يُقدَّم نص سير العمل.',
  'cw.graphTruncated': 'الرسم كبير جدًا — حُذف بعض المشاركين.',
  'cw.showScript': 'أظهر النص الكامل', 'cw.hideScript': 'أخفِ النص الكامل',
  'cw.savedBadge': 'سير عمل محفوظ', 'cw.scopeProject': 'المشروع', 'cw.scopeGlobal': 'عام',
  'cw.amends': 'يعدّل التشغيل', 'cw.scriptUnchanged': 'النص لم يتغير',
  'dg.feedback': 'ملاحظات المترجم',
  'dg.lede': 'فشل فحص الأنواع فلم يعمل شيء. عادت الملاحظات إلى النموذج ليراجع ويعيد الإرسال.',
  'dg.ledeSaved': 'ملف سير العمل المحفوظ لم يجتز فحص الأنواع فلم يعمل شيء. عادت الملاحظات إلى النموذج ليصلح الملف أو يحفظ نسخة مصححة.',
  'dg.count': '{count} ملاحظات', 'dg.countOne': 'ملاحظة واحدة', 'dg.rule': 'قاعدة {code}',
  'dg.truncated': 'حُذفت بعض الملاحظات.',
  'sn.validating': 'جارٍ تشغيل مقتطف سير العمل', 'sn.ran': 'مقتطف سير عمل',
  'sn.code': 'الكود', 'sn.logs': 'السجلات', 'sn.response': 'القيمة المُرجعة',
  'rq.answering': 'جارٍ الرد على السؤال', 'rq.answered': 'تم الرد على السؤال',
  'rq.qid': 'معرّف السؤال', 'rq.answer': 'الرد', 'rq.outcome': 'النتيجة', 'rq.fallback': 'رد',
  'lw.listing': 'جارٍ سرد سير العمل المحفوظ', 'lw.listed': 'سير العمل المحفوظ',
  'lw.count': '{count} سير عمل', 'lw.countOne': 'سير عمل واحد',
  'lw.empty': 'لا يوجد سير عمل محفوظ في هذا المشروع',
  'lw.invalid': 'تعذّرت قراءة {count} ملفات', 'lw.invalidOne': 'تعذّرت قراءة ملف واحد',
  'sc.kind': 'تم تغيير الإعدادات', 'sc.limit': '{n} كحد أقصى في آن واحد', 'sc.limitDefault': 'عاد الحد إلى الافتراضي',
};

class WorkflowStrings {
  final String locale;
  const WorkflowStrings(this.locale);
  String t(String id, [Map<String, Object?> v = const {}]) {
    var s = (locale == 'ar' ? _ar : _en)[id] ?? _en[id] ?? id;
    v.forEach((k, x) => s = s.replaceAll('{$k}', '$x'));
    return s;
  }
}

// ---- data ----

Map<String, Object?>? _m(Object? o) =>
    o is Map ? o.map((k, v) => MapEntry('$k', v)) : null;
num? _n(Object? o) => o is num ? o : null;
String? _s(Object? o) => o is String ? o : null;

class WfPhase {
  final String name, state;
  final int rounds, nodesSettled, nodesRunning;
  final num? enteredAt, exitedAt;
  WfPhase(Map<String, Object?> m)
      : name = _s(m['name']) ?? '',
        state = _s(m['state']) ?? 'ahead',
        rounds = _n(m['rounds'])?.toInt() ?? 0,
        nodesSettled = _n(m['nodesSettled'])?.toInt() ?? 0,
        nodesRunning = _n(m['nodesRunning'])?.toInt() ?? 0,
        enteredAt = _n(m['enteredAt']),
        exitedAt = _n(m['exitedAt']);
}

class WfSubagent {
  final String? name, phaseName, parkedOn, waitCause, instructionsHead, siteId;
  final String ordinal;
  final String state;
  final int tokens, stepsSettled, stepsFailed;
  final num? startedAt, turn, toolCalls, waitSince, retryAfterMs;
  final Map<String, Object?>? lastTool;
  WfSubagent(Map<String, Object?> m)
      : name = _s(m['name']),
        phaseName = _s(m['phaseName']),
        parkedOn = _s(m['parkedOn']),
        waitCause = _s(m['waitCause']),
        instructionsHead = _s(m['instructionsHead']),
        siteId = _s(m['siteId']),
        ordinal = '${m['ordinal'] ?? ''}',
        state = _s(m['state']) ?? 'idle',
        tokens = _n(m['tokens'])?.toInt() ?? 0,
        stepsSettled = _n(m['stepsSettled'])?.toInt() ?? 0,
        stepsFailed = _n(m['stepsFailed'])?.toInt() ?? 0,
        startedAt = _n(m['startedAt']),
        turn = _n(m['turn']),
        toolCalls = _n(m['toolCalls']),
        waitSince = _n(m['waitSince']),
        retryAfterMs = _n(m['retryAfterMs']),
        lastTool = _m(m['lastTool']);
  bool get hasCurrentAsk =>
      startedAt != null || turn != null || toolCalls != null || lastTool != null || instructionsHead != null;
}

class WfHealth {
  final num? lastProgressAt, stalledSince;
  final Map<String, Object?>? concurrency;
  final int consecutiveFailures, cachedSteps;
  final int? leftoverRunning;
  final bool? pendingQuestionsKnown;
  WfHealth(Map<String, Object?> m)
      : lastProgressAt = _n(m['lastProgressAt']),
        stalledSince = _n(m['stalledSince']),
        concurrency = _m(m['concurrency']),
        consecutiveFailures = _n(m['consecutiveFailures'])?.toInt() ?? 0,
        cachedSteps = _n(m['cachedSteps'])?.toInt() ?? 0,
        leftoverRunning = _n(m['leftoverRunning'])?.toInt(),
        pendingQuestionsKnown =
            m['pendingQuestionsKnown'] is bool ? m['pendingQuestionsKnown'] as bool : null;
}

class WorkflowRunView {
  final String status;
  final String? label, summary, result, stopReason;
  final Map<String, Object?>? error;
  final num? generatedAt;
  final int spentTokens, nodesCompleted, nodesFailed, nodesObserved, nodesRunning;
  final List<WfPhase>? phases;
  final List<WfSubagent>? subagents;
  final WfHealth? health;
  final List<Map<String, Object?>> logTail;
  final bool possiblyInterrupted, truncated;

  WorkflowRunView(Map<String, Object?> m)
      : status = _s(m['status']) ?? 'running',
        label = _s(m['label']),
        summary = _s(m['summary']),
        result = _s(m['result']),
        stopReason = _s(m['stopReason']),
        error = _m(m['error']),
        generatedAt = _n(m['generatedAt']),
        spentTokens = _n(_m(m['usage'])?['spentTokens'])?.toInt() ?? 0,
        nodesCompleted = _n(_m(m['usage'])?['nodesCompleted'])?.toInt() ?? 0,
        nodesFailed = _n(_m(m['usage'])?['nodesFailed'])?.toInt() ?? 0,
        nodesObserved = _n(_m(m['usage'])?['nodesObserved'])?.toInt() ?? 0,
        nodesRunning = _n(_m(m['usage'])?['nodesRunning'])?.toInt() ?? 0,
        phases = m['phases'] is List
            ? [for (final p in m['phases'] as List) if (_m(p) != null) WfPhase(_m(p)!)]
            : null,
        subagents = m['subagents'] is List
            ? [for (final p in m['subagents'] as List) if (_m(p) != null) WfSubagent(_m(p)!)]
            : null,
        health = _m(m['health']) != null ? WfHealth(_m(m['health'])!) : null,
        logTail = m['logTail'] is List
            ? [for (final p in m['logTail'] as List) if (_m(p) != null) _m(p)!]
            : const [],
        possiblyInterrupted = m['possiblyInterrupted'] == true,
        truncated = m['truncated'] == true;

  bool get terminal => status == 'completed' || status == 'errored' || status == 'stopped';

  /// Null when the payload is not a get_workflow_run display.
  static WorkflowRunView? tryParse(Map<String, Object?> raw) {
    if (raw['kind'] != 'get_workflow_run' && raw['kind'] != 'get-workflow-run') return null;
    try {
      return WorkflowRunView(raw);
    } catch (_) {
      return null;
    }
  }
}

// ---- widgets ----

Color _stateColor(ToolCardColors c, String s) => switch (s) {
      'executing' || 'parked' || 'current' => c.warning,
      'done' => c.success,
      'failed' => c.destructive,
      'waiting' || 'unfinished' => c.subtle,
      _ => c.subtlest,
    };

/// Wrapping row (flex-wrap, baseline) used for phases, roster and health lines.
class _Row extends StatelessWidget {
  final List<Widget> cells;
  const _Row(this.cells);
  @override
  Widget build(BuildContext context) => Wrap(
      crossAxisAlignment: WrapCrossAlignment.end,
      spacing: 10,
      runSpacing: 4,
      children: cells);
}

Widget _block(ToolCardColors c, List<Widget> kids) => Container(
      padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
      decoration: BoxDecoration(
          color: c.foreground.withValues(alpha: 0.05),
          borderRadius: BorderRadius.circular(16)),
      child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        for (var i = 0; i < kids.length; i++) ...[
          if (i > 0) const SizedBox(height: 6),
          kids[i]
        ]
      ]),
    );

List<String> subagentActivity(WfSubagent s, num? gen, WorkflowStrings l) {
  List<String> settled() {
    if (s.stepsSettled == 0 && s.stepsFailed == 0) return [];
    return [
      l.t(s.stepsSettled == 1 ? 'sa.stepsOne' : 'sa.steps', {'count': s.stepsSettled}),
      if (s.stepsFailed > 0) l.t('sa.stepsFailed', {'count': s.stepsFailed}),
    ];
  }

  if (s.state == 'parked' && s.parkedOn != null) {
    return [l.t('sa.parkedOn', {'qid': s.parkedOn})];
  }
  if (s.state == 'waiting') {
    if (s.waitCause == null) return [];
    final waited = formatWorkflowAge(gen, s.waitSince, l.locale);
    return [
      l.t(s.waitCause == 'slot' ? 'sa.waitingSlot' : 'sa.waitingBackoff'),
      if (waited != null) l.t('sa.waitedFor', {'age': waited}),
      if (s.retryAfterMs != null)
        l.t('sa.retryIn', {'duration': formatWorkflowDuration(s.retryAfterMs!, l.locale)}),
    ];
  }
  if (s.state == 'unfinished' && s.hasCurrentAsk) return [l.t('sa.inFlightAtStop')];
  if (s.hasCurrentAsk) {
    final cells = <String>[];
    final on = formatWorkflowAge(gen, s.startedAt, l.locale);
    if (on != null) cells.add(l.t('sa.onStep', {'age': on}));
    if (s.turn != null) cells.add(l.t('sa.turn', {'count': s.turn!.toInt()}));
    if (s.toolCalls != null) {
      cells.add(l.t(s.toolCalls == 1 ? 'sa.toolCallsOne' : 'sa.toolCalls',
          {'count': s.toolCalls!.toInt()}));
    }
    final lt = s.lastTool;
    if (lt != null) {
      final age = formatWorkflowAge(gen, _n(lt['at']), l.locale);
      cells.add([
        l.t('sa.lastTool', {'name': _s(lt['name']) ?? ''}),
        _s(lt['target']),
        age == null ? null : l.t('age', {'age': age}),
      ].whereType<String>().where((e) => e.isNotEmpty).join(' '));
    }
    return cells.isNotEmpty ? cells : settled();
  }
  return settled();
}

List<String> healthCells(WfHealth h, num? gen, bool terminal, WorkflowStrings l) {
  final cells = <String>[];
  final lp = formatWorkflowAge(gen, h.lastProgressAt, l.locale);
  if (lp != null) cells.add(l.t('h.lastProgress', {'age': lp}));
  final cc = h.concurrency;
  if (cc != null) {
    cells.add(l.t('h.concurrency', {'effective': cc['effective'], 'cap': cc['cap']}));
    if (_s(cc['reason']) != null) cells.add(_s(cc['reason'])!.replaceAll('_', ' '));
    final sa = formatWorkflowAge(gen, _n(cc['since']), l.locale);
    if (sa != null) cells.add(l.t('h.since', {'age': sa}));
  }
  if (!terminal) {
    final sa = formatWorkflowAge(gen, h.stalledSince, l.locale);
    cells.add(h.stalledSince == null
        ? l.t('h.notStalled')
        : sa == null
            ? l.t('h.stalledNoClock')
            : l.t('h.stalled', {'age': sa}));
  }
  if (h.consecutiveFailures > 0) {
    cells.add(l.t(h.consecutiveFailures == 1 ? 'h.failuresOne' : 'h.failures',
        {'count': h.consecutiveFailures}));
  }
  if (h.cachedSteps > 0) {
    cells.add(l.t(h.cachedSteps == 1 ? 'h.cachedOne' : 'h.cached', {'count': h.cachedSteps}));
  }
  return cells;
}

class WorkflowRunBody extends StatelessWidget {
  final WorkflowRunView run;
  final WorkflowStrings l;
  const WorkflowRunBody({super.key, required this.run, this.l = const WorkflowStrings('en')});

  @override
  Widget build(BuildContext context) {
    final c = ToolCardTheme.of(context);
    final gen = run.generatedAt;
    final terminal = run.terminal;
    TextStyle mono(Color col) => TextStyle(
        color: col,
        fontSize: 12,
        height: 18 / 12,
        fontFamily: ReevTypography.monoFamily,
        package: 'reev_design',
        fontFamilyFallback: ReevTypography.monoFallback);
    final kids = <Widget>[];

    if ((run.summary ?? '').isNotEmpty) {
      kids.add(Text(run.summary!, style: TextStyle(color: c.foreground)));
    }
    if (run.health?.pendingQuestionsKnown == false) {
      kids.add(Text(l.t('questionsUnknown'),
          style: TextStyle(color: c.warning, fontSize: 12)));
    }
    if (run.error != null) {
      kids.add(SelectableText('${run.error!['code']}: ${run.error!['message']}',
          style: TextStyle(color: c.destructive)));
    }
    if (run.status == 'completed' && (run.result ?? '').isNotEmpty) {
      String? json;
      try {
        final v = jsonDecode(run.result!);
        if (v is Map || v is List) json = const JsonEncoder.withIndent('  ').convert(v);
      } catch (_) {}
      kids.add(json != null
          ? ReevFakeGlass(
              borderRadius: BorderRadius.circular(20),
              padding: const EdgeInsets.all(12),
              child: ConstrainedBox(
                  constraints: const BoxConstraints(maxHeight: 320),
                  child: SingleChildScrollView(
                      child: Directionality(
                          textDirection: TextDirection.ltr,
                          child: SelectableText(json, style: mono(c.foreground))))))
          : Text(run.result!, style: TextStyle(color: c.foreground)));
    }

    final phases = run.phases;
    if (phases != null && phases.isNotEmpty) {
      kids.add(_block(c, [
        for (var i = 0; i < phases.length; i++) _phaseRow(c, phases[i], i, gen, terminal),
      ]));
    }
    final subs = run.subagents;
    if (subs != null && subs.isNotEmpty) {
      kids.add(_block(c, [for (final s in subs) _subRow(c, s, gen, mono)]));
    }
    final h = run.health;
    if (h != null) {
      final cells = healthCells(h, gen, terminal, l);
      final leftover = terminal ? h.leftoverRunning : null;
      if (cells.isNotEmpty || leftover != null) {
        kids.add(Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          if (cells.isNotEmpty)
            _Row([for (final x in cells) Text(x, style: TextStyle(color: c.subtlest, fontSize: 12))]),
          if (leftover != null)
            Padding(
                padding: const EdgeInsets.only(top: 4),
                child: Text(
                    l.t(leftover == 1 ? 'h.leftoverOne' : 'h.leftover', {'count': leftover}),
                    style: TextStyle(color: c.warning, fontSize: 12))),
        ]));
      }
    }

    // status line
    final statusColor = switch (run.status) {
      'completed' => c.success,
      'errored' => c.destructive,
      'running' => c.warning,
      _ => c.subtle,
    };
    final dot = Text('·', style: TextStyle(color: c.subtlest, fontSize: 12));
    TextStyle small(Color col) => TextStyle(color: col, fontSize: 12);
    kids.add(_Row([
      Text(l.t('st.${run.status}'), style: small(statusColor)),
      if (run.stopReason != null && l.t('stop.${run.stopReason}') != 'stop.${run.stopReason}')
        Text(l.t('stop.${run.stopReason}'), style: small(c.subtlest)),
      dot,
      if (!terminal) ...[
        Text(
            l.t('steps', {
              'done': run.nodesCompleted + run.nodesFailed,
              'total': run.nodesObserved
            }),
            style: small(c.subtlest)),
        dot,
        Text(l.t('runningNodes', {'count': run.nodesRunning}), style: small(c.subtlest)),
        dot,
      ],
      Text(l.t('tokens', {'tokens': formatWorkflowTokenCount(run.spentTokens)}),
          style: small(c.subtlest)),
    ]));

    if (run.status != 'completed') {
      final lines = [
        for (final e in run.logTail)
          () {
            final age = formatWorkflowAge(gen, _n(e['at']), l.locale);
            final msg = _s(e['message']) ?? '';
            return msg.trim().isEmpty
                ? ''
                : '${age == null ? '' : '${l.t('age', {'age': age})}  '}$msg';
          }()
      ].where((e) => e.isNotEmpty).join('\n');
      if (lines.isNotEmpty) {
        kids.add(ReevFakeGlass(
            borderRadius: BorderRadius.circular(20),
            padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
            child: ConstrainedBox(
                constraints: const BoxConstraints(maxHeight: 320),
                child: SingleChildScrollView(
                    child: Directionality(
                        textDirection: TextDirection.ltr,
                        child: SelectableText(lines, style: mono(c.subtle)))))));
      }
    }
    if (run.possiblyInterrupted) {
      kids.add(Text(l.t('interrupted'), style: TextStyle(color: c.warning, fontSize: 12)));
    }
    if (run.truncated) {
      kids.add(Text(l.t('truncated'), style: TextStyle(color: c.subtle, fontSize: 11)));
    }
    return Padding(
      padding: const EdgeInsets.only(bottom: 8, top: 4),
      child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        for (var i = 0; i < kids.length; i++) ...[
          if (i > 0) const SizedBox(height: 8),
          kids[i]
        ]
      ]),
    );
  }

  Widget _phaseRow(ToolCardColors c, WfPhase p, int i, num? gen, bool terminal) {
    final cells = <String>[];
    if (p.rounds > 0) {
      cells.add(l.t(p.rounds == 1 ? 'ph.roundsOne' : 'ph.rounds', {'count': p.rounds}));
    }
    if (p.nodesSettled > 0) cells.add(l.t('ph.settled', {'count': p.nodesSettled}));
    if (p.nodesRunning > 0) {
      cells.add(l.t(terminal ? 'ph.unfinishedN' : 'ph.running', {'count': p.nodesRunning}));
    }
    String? dur;
    if (p.enteredAt != null) {
      if (p.exitedAt != null) {
        dur = formatWorkflowDuration(p.exitedAt! - p.enteredAt!, l.locale);
      } else if (!terminal) {
        final so = formatWorkflowAge(gen, p.enteredAt, l.locale);
        if (so != null) dur = l.t('ph.soFar', {'duration': so});
      }
    }
    return _Row([
      SizedBox(
          width: 22,
          child: Text('\u2066${i + 1}.\u2069',
              textAlign: TextAlign.end, style: TextStyle(color: c.subtlest))),
      Text(p.name, style: TextStyle(color: c.foreground)),
      Text(l.t('ph.${p.state}'), style: TextStyle(color: _stateColor(c, p.state))),
      for (final x in cells) Text(x, style: TextStyle(color: c.subtle)),
      if (dur != null) Text(dur, style: TextStyle(color: c.subtlest)),
    ]);
  }

  Widget _subRow(ToolCardColors c, WfSubagent s, num? gen, TextStyle Function(Color) mono) {
    final act = subagentActivity(s, gen, l);
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      _Row([
        if (s.name != null) Text(s.name!, style: TextStyle(color: c.foreground, fontSize: 12)),
        Directionality(
            textDirection: TextDirection.ltr,
            child: Text('${s.siteId ?? ''}@${s.ordinal}',
                style: mono(c.subtlest).copyWith(fontSize: 11))),
        Text(l.t('sa.${s.state}'),
            style: TextStyle(color: _stateColor(c, s.state), fontSize: 12)),
        if (s.phaseName != null)
          Text(l.t('sa.phase', {'name': s.phaseName}),
              style: TextStyle(color: c.subtle, fontSize: 12)),
        for (final x in act) Text(x, style: TextStyle(color: c.subtle, fontSize: 12)),
        if (s.tokens > 0)
          Text(l.t('tokens', {'tokens': formatWorkflowTokenCount(s.tokens)}),
              style: TextStyle(color: c.subtlest, fontSize: 12)),
      ]),
      if ((s.instructionsHead ?? '').isNotEmpty)
        Padding(
            padding: const EdgeInsetsDirectional.only(start: 12, top: 2),
            child: Text(l.t('sa.task', {'task': s.instructionsHead}),
                style: TextStyle(color: c.subtle, fontSize: 12))),
    ]);
  }
}

String formatWorkflowTimestamp(num epochMs) {
  final d = DateTime.fromMillisecondsSinceEpoch(epochMs.toInt());
  String p(int n) => n.toString().padLeft(2, '0');
  return '${p(d.month)}/${p(d.day)} ${p(d.hour)}:${p(d.minute)}';
}

class WfRunRow {
  final String runId, label, status;
  final String? stopReason;
  final bool ownedByThisSession, possiblyInterrupted;
  final num updatedAt, spentTokens;
  WfRunRow(Map<String, Object?> m)
      : runId = _s(m['runId']) ?? '',
        label = _s(m['label']) ?? _s(m['runId']) ?? '',
        status = _s(m['status']) ?? 'running',
        stopReason = _s(m['stopReason']),
        ownedByThisSession = m['ownedByThisSession'] == true,
        possiblyInterrupted = m['possiblyInterrupted'] == true,
        updatedAt = _n(m['updatedAt']) ?? 0,
        spentTokens = _n(m['spentTokens']) ?? 0;
}

class WorkflowRunList {
  final List<WfRunRow> runs;
  final bool truncated;
  WorkflowRunList(this.runs, this.truncated);
  static WorkflowRunList? tryParse(Map<String, Object?> raw) {
    if ((raw['kind'] != 'list_workflow_runs' && raw['kind'] != 'list-workflow-runs') || raw['runs'] is! List) return null;
    return WorkflowRunList([
      for (final r in raw['runs'] as List)
        if (_m(r) != null) WfRunRow(_m(r)!)
    ], raw['truncated'] == true);
  }
}

Color _runStatusColor(ToolCardColors c, String s) => switch (s) {
      'completed' => c.success,
      'errored' => c.destructive,
      'running' => c.warning,
      _ => c.subtle,
    };

/// Body of ListWorkflowRuns: one wrapping row per run, dot + status word,
/// label, "this session" tag (plain text, no border), warning, time, tokens.
class WorkflowRunListBody extends StatelessWidget {
  final WorkflowRunList list;
  final WorkflowStrings l;
  const WorkflowRunListBody({super.key, required this.list, this.l = const WorkflowStrings('en')});
  @override
  Widget build(BuildContext context) {
    final c = ToolCardTheme.of(context);
    TextStyle mono(Color col, double sz) => TextStyle(
        color: col,
        fontSize: sz,
        fontFamily: ReevTypography.monoFamily,
        package: 'reev_design',
        fontFamilyFallback: ReevTypography.monoFallback);
    if (list.runs.isEmpty) {
      return Text(l.t('lr.empty'), style: TextStyle(color: c.subtlest, fontSize: 12));
    }
    return Padding(
      padding: const EdgeInsets.only(bottom: 8, top: 4),
      child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        for (final r in list.runs)
          Padding(
            padding: const EdgeInsets.only(bottom: 6),
            child: Wrap(
                crossAxisAlignment: WrapCrossAlignment.center,
                spacing: 8,
                runSpacing: 2,
                children: [
                  Row(mainAxisSize: MainAxisSize.min, children: [
                    Container(
                        width: 6,
                        height: 6,
                        decoration: BoxDecoration(
                            color: _runStatusColor(c, r.status), shape: BoxShape.circle)),
                    const SizedBox(width: 6),
                    Text(l.t('st.${r.status}'),
                        style: TextStyle(color: _runStatusColor(c, r.status), fontSize: 12)),
                    if (r.stopReason != null && l.t('stop.${r.stopReason}') != 'stop.${r.stopReason}') ...[
                      const SizedBox(width: 6),
                      Text(l.t('stop.${r.stopReason}'),
                          style: TextStyle(color: c.subtlest, fontSize: 11)),
                    ],
                  ]),
                  Directionality(
                      textDirection: TextDirection.ltr,
                      child: Text(r.label, style: mono(c.subtle, 13))),
                  if (r.ownedByThisSession)
                    Text(l.t('lr.own'), style: TextStyle(color: c.subtlest, fontSize: 11)),
                  if (r.possiblyInterrupted)
                    Text(l.t('lr.interrupted'), style: TextStyle(color: c.warning, fontSize: 11)),
                  Directionality(
                      textDirection: TextDirection.ltr,
                      child: Text(formatWorkflowTimestamp(r.updatedAt),
                          style: mono(c.subtlest, 11))),
                  Directionality(
                      textDirection: TextDirection.ltr,
                      child: Text(formatWorkflowTokenCount(r.spentTokens),
                          style: mono(c.subtlest, 11))),
                ]),
          ),
        if (list.truncated)
          Text(l.t('lr.truncated'), style: TextStyle(color: c.subtle, fontSize: 11)),
      ]),
    );
  }
}
