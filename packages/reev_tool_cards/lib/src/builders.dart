import 'dart:convert';
import 'cua.dart';
import 'package:material_ui/material_ui.dart';
import 'identity.dart';
import 'model.dart';
import 'partial_json.dart';
import 'spec.dart';
import 'workflow_run.dart';

String _s(Object? o) => o is String ? o : (o == null ? '' : '$o');
String _clip(String s, [int n = 200]) {
  final one = s.replaceAll(RegExp(r'\s+'), ' ').trim();
  return one.length > n ? '${one.substring(0, n)}…' : one;
}

String basename(String p) {
  final i = p.lastIndexOf(RegExp(r'[\\/]'));
  return i < 0 ? p : p.substring(i + 1);
}

String relPath(String p, String ws) {
  if (ws.isNotEmpty && p.startsWith(ws)) {
    final r = p.substring(ws.length).replaceFirst(RegExp(r'^[\\/]'), '');
    return r.isEmpty ? p : r;
  }
  return p;
}

/// While streaming, input comes from partial JSON text.
Map<String, Object?> effectiveInput(ToolCallRow r) {
  if (r.status == ToolRowStatus.inputStreaming &&
      (r.inputText ?? '').isNotEmpty) {
    final v = parsePartialJson(r.inputText!).value;
    if (v is Map) return v.map((k, v) => MapEntry('$k', v));
    return const {};
  }
  return r.inputMap;
}

String statusLabel(CardStatus s, ToolStrings l) => switch (s) {
      CardStatus.pending => l.t('pending'),
      CardStatus.running => l.t('running'),
      CardStatus.done => l.t('done'),
      CardStatus.failed => l.t('failed'),
      CardStatus.stopped => l.t('stopped'),
    };

ToolCardSpec _base(ToolCallRow r, ToolContext c,
    {required String kind,
    IconData? icon,
    String primary = '',
    String? secondary,
    String? detail,
    BodyKind body = BodyKind.text,
    String? bodyText,
    List<Object?> data = const [],
    String? diffCount,
    bool autoOpen = false,
    bool forceLtr = true,
    String? action,
    bool canToggle = true,
    bool hideSecondaryWhenOpen = false,
    bool secondaryMono = false,
    bool separator = false,
    bool fileChip = false}) {
  final st = cardStatusOf(r.status);
  final text = bodyText ?? r.outputText;
  return ToolCardSpec(
    icon: icon,
    kindLabel: kind,
    kindDetail: detail,
    primaryText: primary,
    secondaryText: secondary,
    diffCount: diffCount,
    status: st,
    statusLabel: statusLabel(st, c.l10n),
    bodyKind: body,
    bodyText: text,
    bodyData: data,
    errorText: r.status == ToolRowStatus.error
        ? (r.errorMessage ?? r.outputText ?? '')
        : null,
    truncated: r.outputTruncated,
    autoOpen: autoOpen,
    autoCollapseOnComplete: autoOpen,
    forceLtr: forceLtr,
    summaryActionId: action,
    canToggle: canToggle,
    hideSecondaryWhenOpen: hideSecondaryWhenOpen,
    secondaryMono: secondaryMono,
    separator: separator,
    fileChip: fileChip,
    showFailureStatus: r.status == ToolRowStatus.error,
    isRunning: r.status == ToolRowStatus.running,
  );
}

typedef SpecBuilder = ToolCardSpec Function(ToolCallRow r, ToolContext c);

ToolCardSpec buildExecute(ToolCallRow r, ToolContext c) {
  final i = effectiveInput(r);
  final d = r.display is BashDisplay ? r.display as BashDisplay : null;
  final cmd = _s(i['command']).trim();
  final running = r.status == ToolRowStatus.running;
  final dispOut = d == null
      ? ''
      : [d.stdout, d.stderr].where((e) => e.isNotEmpty).join('\n');
  final rawOut = dispOut.isNotEmpty
      ? dispOut
      : ((running ? r.outputPreview : r.outputText) ?? '');
  // original ExecuteOutput prepends "Exit code N" for non-zero exits
  final out = (d != null && d.exitCode != null && d.exitCode != 0)
      ? 'Exit code ${d.exitCode}${rawOut.isEmpty ? '' : '\n$rawOut'}'
      : rawOut;
  var st = cardStatusOf(r.status);
  final nonZero = d != null && d.exitCode != null && d.exitCode != 0;
  // original: a non-zero exit is NOT a failed card; output starts with "Exit code N"
  final failedText = r.status == ToolRowStatus.error
      ? (r.errorMessage ?? r.outputText ?? '')
      : null;
  return ToolCardSpec(
    icon: Icons.terminal,
    // original: kindLabel "Running" while running, else "Terminal"
    kindLabel: running ? c.l10n.t('running') : c.l10n.t('terminal'),
    primaryText: cmd.isEmpty ? c.l10n.t('terminal') : '',
    secondaryText: cmd.isEmpty ? null : cmd,
    secondaryMono: false, // original renders it as <code class=font-sans>
    hideSecondaryWhenOpen: true,
    status: st,
    statusLabel: statusLabel(st, c.l10n),
    bodyKind: BodyKind.execute,
    bodyText: out,
    bodyData: [cmd],
    errorText: failedText,
    showFailureStatus: st == CardStatus.failed,
    isRunning: running,
    truncated: (d?.truncated ?? false) || r.outputTruncated,
    forceLtr: true,
  );
}

ToolCardSpec buildRead(ToolCallRow r, ToolContext c) {
  final i = effectiveInput(r);
  final p = _s(i['file_path'] ?? i['path']);
  final rel = relPath(p, c.workspacePath);
  final running = r.status == ToolRowStatus.running ||
      r.status == ToolRowStatus.inputStreaming;
  // original: kind "Read"/"Reading", primary = file chip, secondary = path, no body
  final dir = p.contains('/')
      ? '${p.substring(0, p.lastIndexOf('/'))}/'
      : null; // original shows the path's dir with trailing slash
  return _base(r, c,
      kind: running ? c.l10n.t('reading') : c.l10n.t('read'),
      icon: Icons.search,
      primary: basename(p),
      secondary: dir,
      body: BodyKind.none,
      fileChip: true,
      canToggle: false);
}

ToolCardSpec buildSearch(ToolCallRow r, ToolContext c) {
  final i = effectiveInput(r);
  final q = _s(i['pattern'] ?? i['query'] ?? i['prompt']);
  final p = _s(i['path']);
  final running = r.status == ToolRowStatus.running ||
      r.status == ToolRowStatus.inputStreaming;
  // original: one full-sentence primary text, no secondary, no body
  final sentence = p.isEmpty
      ? _clip(q, 120)
      : '${_clip(q, 120)} ${relPath(p, c.workspacePath)}';
  return _base(r, c,
      kind: running ? c.l10n.t('searching') : c.l10n.t('search'),
      icon: Icons.search,
      primary: sentence,
      body: BodyKind.none,
      canToggle: false);
}

ToolCardSpec buildWebFetch(ToolCallRow r, ToolContext c) {
  final i = effectiveInput(r);
  final running = r.status == ToolRowStatus.running ||
      r.status == ToolRowStatus.inputStreaming;
  // original web-fetch.tsx: canToggle=false, primary = trimmed url only
  return _base(r, c,
      kind: running ? c.l10n.t('fetching') : c.l10n.t('fetch'),
      icon: Icons.public,
      primary: _s(i['url']).trim(),
      body: BodyKind.none,
      canToggle: false);
}

ToolCardSpec buildEdit(ToolCallRow r, ToolContext c) {
  final i = effectiveInput(r);
  final d = r.display is FileDiffDisplay ? r.display as FileDiffDisplay : null;
  final path = d?.filePath.isNotEmpty == true
      ? d!.filePath
      : _s(i['file_path'] ?? i['path']);
  final n = r.toolName.toLowerCase();
  String kind = c.l10n.t('edit');
  if (n == 'write')
    kind = i.containsKey('content') && d == null
        ? c.l10n.t('write')
        : c.l10n.t('write');
  if (n == 'applypatch' || n == 'apply_patch') kind = c.l10n.t('edit');
  int add = d?.additions ?? 0, del = d?.deletions ?? 0;
  if (d == null && (i['new_string'] != null || i['old_string'] != null)) {
    add = _s(i['new_string']).isEmpty
        ? 0
        : _s(i['new_string']).split('\n').length;
    del = _s(i['old_string']).isEmpty
        ? 0
        : _s(i['old_string']).split('\n').length;
  }
  final hunks = d?.hunks ??
      (i['old_string'] != null || i['new_string'] != null
          ? [
              DiffHunk(oldStart: 1, newStart: 1, lines: [
                ..._s(i['old_string'])
                    .split('\n')
                    .where((l) => _s(i['old_string']).isNotEmpty)
                    .map((l) => '-$l'),
                ..._s(i['new_string'])
                    .split('\n')
                    .where((l) => _s(i['new_string']).isNotEmpty)
                    .map((l) => '+$l'),
              ])
            ]
          : <DiffHunk>[]);
  return _base(r, c,
      kind: kind,
      icon: Icons.edit_outlined,
      primary: basename(path),
      secondary: relPath(path, c.workspacePath).contains('/')
          ? relPath(path, c.workspacePath)
              .substring(0, relPath(path, c.workspacePath).lastIndexOf('/'))
          : null,
      diffCount: (add + del) == 0 ? null : '+$add -$del',
      body: BodyKind.diff,
      bodyText: '',
      data: hunks);
}

ToolCardSpec buildTodo(ToolCallRow r, ToolContext c) {
  final i = effectiveInput(r);
  final todos = (i['todos'] is List ? i['todos'] as List : const [])
      .whereType<Map>()
      .map((m) => {
            'content': _s(m['content']),
            'status': _s(m['status']),
            'priority': _s(m['priority']),
          })
      .toList();
  final done = todos.where((t) => t['status'] == 'completed').length;
  final active = todos.where((t) => t['status'] == 'in_progress').toList();
  // original: kind "Todo", primary = active step title, secondary = done/total (mono)
  return _base(r, c,
      kind: c.l10n.t('todo'),
      icon: Icons.checklist,
      primary: active.isNotEmpty
          ? active.first['content']!
          : c.l10n.t('currentTask'),
      secondary: todos.isEmpty ? null : '$done/${todos.length}',
      secondaryMono: true,
      body: BodyKind.todo,
      bodyText: '',
      data: todos,
      forceLtr: false);
}

ToolCardSpec buildAgent(ToolCallRow r, ToolContext c) {
  final i = effectiveInput(r);
  final complete = r.status != ToolRowStatus.inputStreaming;
  final type = _s(i['subagent_type']).isNotEmpty
      ? _s(i['subagent_type'])
      : (complete ? 'general' : '');
  // original agent.tsx: label "SubAgent", agent name as kindDetail, canToggle=false,
  // whole row opens the child session (side pane / drawer on phones).
  return _base(r, c,
      kind: c.l10n.t('subagent'),
      icon: Icons.smart_toy_outlined,
      detail: type.isEmpty ? null : type,
      primary: _clip(_s(i['description']), 120),
      body: BodyKind.none,
      canToggle: false,
      forceLtr: false,
      action: r.toolCallId);
}

ToolCardSpec buildAsk(ToolCallRow r, ToolContext c) {
  final i = effectiveInput(r);
  final qs = i['questions'] is List ? i['questions'] as List : const [];
  final running = r.status == ToolRowStatus.running ||
      r.status == ToolRowStatus.inputStreaming ||
      r.status == ToolRowStatus.pendingApproval;
  final texts = [
    for (final q in qs)
      if (q is Map) _s(q['question'])
  ];
  // original ask-question.tsx: "Asking questions"/"Asked", secondary "{n} questions",
  // toggle only when not running, body = questions list under a left border.
  final base = _base(r, c,
      kind: running ? c.l10n.t('asking') : c.l10n.t('asked'),
      icon: Icons.help_outline,
      primary: '',
      secondary: running ? null : c.l10n.f('questionsCount', '${qs.length}'),
      body: BodyKind.questions,
      bodyText: '',
      canToggle: !running,
      forceLtr: false);
  return base.withQuestions(texts);
}

ToolCardSpec buildSkill(ToolCallRow r, ToolContext c) {
  final i = effectiveInput(r);
  final running = r.status == ToolRowStatus.running ||
      r.status == ToolRowStatus.inputStreaming;
  return _base(r, c,
      kind: running ? c.l10n.t('skillRunning') : c.l10n.t('skillRan'),
      icon: Icons.bolt,
      primary: _s(i['skill'] ?? i['name']),
      secondary: _s(i['args']).isEmpty ? null : _clip(_s(i['args']), 80));
}

ToolCardSpec buildMessage(ToolCallRow r, ToolContext c) {
  final i = effectiveInput(r);
  final sending = r.status == ToolRowStatus.running ||
      r.status == ToolRowStatus.inputStreaming;
  return _base(r, c,
      kind: sending ? c.l10n.t('sending') : c.l10n.t('message'),
      icon: Icons.send_outlined,
      primary: _s(i['to']),
      secondary: _clip(_s(i['message']), 80),
      forceLtr: false);
}

ToolCardSpec buildTaskControl(ToolCallRow r, ToolContext c) {
  final i = effectiveInput(r);
  final d = r.display;
  String sec = '';
  if (d is TaskStopDisplay) sec = d.command;
  if (d is TaskOutputDisplay) sec = d.status;
  final stop =
      d is TaskStopDisplay || r.toolName.toLowerCase().contains('stop');
  return _base(r, c,
      kind: stop ? c.l10n.t('taskStop') : c.l10n.t('task'),
      icon: Icons.assignment_outlined,
      primary: _s(i['task_id']),
      secondary: sec.isEmpty ? null : sec);
}

ToolCardSpec buildGoal(ToolCallRow r, ToolContext c) => _base(r, c,
    kind: c.l10n.t('goal'),
    icon: Icons.flag_outlined,
    secondary: r.status == ToolRowStatus.error
        ? null
        : statusLabel(cardStatusOf(r.status), c.l10n),
    primary: _clip(_s(effectiveInput(r)['content']), 120),
    forceLtr: false);

/// Provisional builders for families whose original renderer source was not
/// available at build time (cua, submit-result, workflow question / rows).
/// They route by name and show kind + first useful input field + status; the
/// final visuals follow the original renderers once received.
ToolCardSpec _simple(ToolCallRow r, ToolContext c, String kind, IconData icon,
    List<String> keys) {
  final i = effectiveInput(r);
  var primary = '';
  for (final k in keys) {
    final v = _s(i[k]);
    if (v.isNotEmpty) {
      primary = v;
      break;
    }
  }
  return _base(r, c,
      kind: kind,
      icon: icon,
      primary: _clip(primary, 120),
      secondary: r.status == ToolRowStatus.error
          ? null
          : statusLabel(cardStatusOf(r.status), c.l10n),
      bodyText: r.outputText,
      forceLtr: false);
}

ToolCardSpec buildCua(ToolCallRow r, ToolContext c) => buildCuaCard(r, c);

Object? _tryJson(String s) {
  final v = s.trim();
  if (v.isEmpty) return null;
  try {
    final o = jsonDecode(v);
    return (o is Map || o is List) ? o : null;
  } catch (_) {
    return null;
  }
}

String? _text(Object? o) => o is String && o.trim().isNotEmpty ? o : null;

String _oneLine(String s, [int n = 160]) {
  final one = s.replaceAll(RegExp(r'\s+'), ' ').trim();
  return one.length > n ? '${one.substring(0, n)}…' : one;
}

ToolCardSpec _sectionCard(ToolCallRow r, ToolContext c,
    {required String kind,
    required IconData icon,
    required String primary,
    required List<List<String>> sections,
    bool failed = false,
    String? failTooltip}) {
  final st = cardStatusOf(r.status);
  return ToolCardSpec(
    icon: icon,
    kindLabel: kind,
    primaryText: primary,
    status: st,
    statusLabel: failed ? statusLabel(CardStatus.failed, c.l10n) : '',
    errorText: failed ? failTooltip : null,
    showFailureStatus: failed,
    bodyKind: BodyKind.sections,
    bodyData: sections,
    canToggle: sections.isNotEmpty,
    hideSecondaryWhenOpen: true,
    isRunning: r.status == ToolRowStatus.running,
    forceLtr: false,
  );
}

bool _inFlight(ToolRowStatus s) =>
    s == ToolRowStatus.running ||
    s == ToolRowStatus.inputStreaming ||
    s == ToolRowStatus.pendingApproval;

/// submit-result.tsx: kind by phase, one-line preview, body "Result" as prose
/// or pretty JSON; a rejected submit is a flat row with a failure tooltip.
ToolCardSpec buildSubmitResult(ToolCallRow r, ToolContext c) {
  final l = c.l10n;
  final i = effectiveInput(r);
  final hasResult = i.containsKey('result');
  Object? res = i['result'];
  if (res is String) res = _tryJson(res) ?? res;
  final rejected = r.status == ToolRowStatus.error;
  final stopped = r.status == ToolRowStatus.cancelled;
  final submitting = !rejected && !stopped && _inFlight(r.status);
  final kind = l.t(rejected
      ? 'subRejected'
      : stopped
          ? 'subStopped'
          : submitting
              ? 'subSubmitting'
              : 'subSubmitted');
  final isProse = res is String;
  final bodyText = !hasResult
      ? ''
      : isProse
          ? res
          : const JsonEncoder.withIndent('  ').convert(res);
  final preview =
      !hasResult ? null : _oneLine(res is String ? res : jsonEncode(res));
  return _sectionCard(r, c,
      kind: kind,
      icon: Icons.assignment_turned_in_outlined,
      primary: (preview == null || preview.isEmpty) ? 'submit_result' : preview,
      sections: (!rejected && hasResult)
          ? [
              [l.t('secResult'), bodyText, isProse ? 'prose' : 'code']
            ]
          : const [],
      failed: rejected,
      failTooltip: r.errorMessage ?? _text(r.outputText));
}

/// resolve-workflow-question.tsx: answer to an escalated question (qid, answer, outcome).
ToolCardSpec buildWorkflowQuestion(ToolCallRow r, ToolContext c) {
  final l = c.l10n;
  final i = effectiveInput(r);
  final qid = _text(i['question_id']);
  final answer = _text(i['answer']);
  final failed = r.status == ToolRowStatus.error;
  final asking = !failed && _inFlight(r.status);
  final outcome = failed
      ? (r.errorMessage ?? _text(r.outputText))
      : asking
          ? null
          : _text(r.outputText);
  final preview = answer == null ? null : _oneLine(answer);
  return _sectionCard(r, c,
      kind: l.t(asking ? 'rqAnswering' : 'rqAnswered'),
      icon: Icons.question_answer_outlined,
      primary: preview ?? l.t('rqName'),
      sections: [
        if (qid != null) [l.t('rqId'), qid, 'mono'],
        if (answer != null) [l.t('secAnswer'), answer, 'prose'],
        if (outcome != null)
          [l.t('secOutcome'), outcome, failed ? 'error' : 'subtle'],
      ],
      failed: failed,
      failTooltip: outcome);
}

/// escalate.tsx: sub-agent question parked for the coordinator.
ToolCardSpec buildEscalate(ToolCallRow r, ToolContext c) {
  final l = c.l10n;
  final i = effectiveInput(r);
  final q = _text(i['question']);
  final ctx = _text(i['context']);
  final failed = r.status == ToolRowStatus.error;
  final asking = !failed && _inFlight(r.status);
  final ans = asking ? null : _text(r.outputText);
  return _sectionCard(r, c,
      kind: l.t(asking ? 'esAsking' : 'esAsked'),
      icon: Icons.help_outline,
      primary: q == null ? l.t('esName') : _oneLine(q),
      sections: [
        if (q != null) [l.t('secQuestion'), q, 'prose'],
        if (ctx != null) [l.t('secContext'), ctx, 'subtle'],
        if (ans != null) [l.t('secAnswer'), ans, 'prose'],
      ],
      failed: failed,
      failTooltip: r.errorMessage ?? _text(r.outputText));
}

ToolCardSpec buildPlan(ToolCallRow r, ToolContext c) {
  final i = effectiveInput(r);
  return _base(r, c,
      kind: r.toolName.toLowerCase() == 'exitplanmode'
          ? c.l10n.t('mode')
          : c.l10n.t('plan'),
      icon: Icons.map_outlined,
      primary: _clip(_s(i['plan'] ?? i['content']), 120),
      bodyText: _s(i['plan'] ?? i['content']).isNotEmpty
          ? _s(i['plan'] ?? i['content'])
          : r.outputText,
      forceLtr: false);
}

String formatMcpIdentifier(String v) {
  final w = v
      .trim()
      .replaceAll(RegExp(r'[-_]+'), ' ')
      .replaceAll(RegExp(r'\s+'), ' ');
  return w.isEmpty ? v : w[0].toUpperCase() + w.substring(1);
}

/// plugin:<plugin>:<server> shows only the last segment (original formatMcpServerLabel).
String formatMcpServerLabel(String v) {
  final seg =
      v.split(':').map((e) => e.trim()).where((e) => e.isNotEmpty).toList();
  final id =
      seg.isNotEmpty && seg.first.toLowerCase() == 'plugin' && seg.length > 1
          ? seg.last
          : v;
  return formatMcpIdentifier(id);
}

/// Drops a repeated "<Server> " prefix so we never show "Firebase / Firebase get env".
String formatMcpToolLabel(String tool, String serverLabel) {
  final f = formatMcpIdentifier(tool);
  final prefix = '$serverLabel ';
  return serverLabel.isNotEmpty &&
          f.toLowerCase().startsWith(prefix.toLowerCase())
      ? formatMcpIdentifier(f.substring(prefix.length))
      : f;
}

ToolCardSpec buildMcp(ToolCallRow r, ToolContext c) {
  final (srv, tool) = splitMcpName(r.toolName);
  final d = r.display is McpDisplay ? r.display as McpDisplay : null;
  final server = d?.serverName.isNotEmpty == true ? d!.serverName : srv;
  final serverLabel = server.isEmpty ? '' : formatMcpServerLabel(server);
  final toolName = d?.toolName.isNotEmpty == true ? d!.toolName : tool;
  final input = effectiveInput(r);
  final summaryOnly = r.status == ToolRowStatus.pendingApproval ||
      r.status == ToolRowStatus.cancelled;
  return _base(r, c,
      kind: c.l10n.t('mcp'),
      icon: Icons.extension_outlined,
      detail: serverLabel.isEmpty ? null : serverLabel,
      primary: formatMcpToolLabel(toolName, serverLabel),
      secondary:
          r.status == ToolRowStatus.cancelled ? c.l10n.t('stopped') : null,
      separator: true,
      canToggle: !summaryOnly,
      body: BodyKind.mcp,
      bodyText: r.outputText ?? '',
      data: [d?.description, input.isEmpty ? null : input]);
}

ToolCardSpec buildRepl(ToolCallRow r, ToolContext c) => _base(r, c,
    kind: '', // original node-repl: kindLabel null, summary text only
    icon: Icons.code,
    primary: _s(effectiveInput(r)['code']).isEmpty
        ? c.l10n.t('repl')
        : _clip(_s(effectiveInput(r)['code']), 120),
    body: BodyKind.code);

ToolCardSpec buildSession(ToolCallRow r, ToolContext c) => _base(r, c,
    kind: c.l10n.t('session'),
    icon: Icons.history,
    primary: _clip(
        _s(effectiveInput(r)['query'] ?? effectiveInput(r)['strategy']), 100));

ToolCardSpec buildAutomation(ToolCallRow r, ToolContext c) {
  final i = effectiveInput(r);
  return _base(r, c,
      kind: c.l10n.t('automation'),
      icon: Icons.schedule,
      primary: _s(i['cron'] ?? i['schedule']),
      secondary: _clip(_s(i['task']), 80));
}

ToolCardSpec buildToolSearch(ToolCallRow r, ToolContext c) => _base(r, c,
    kind: c.l10n.t('tool'),
    icon: Icons.manage_search,
    primary: _s(effectiveInput(r)['query']));

ToolCardSpec buildGetWorkflowRun(
    ToolCallRow r, ToolContext c, WorkflowRunView run) {
  final l = WorkflowStrings(c.l10n.locale);
  final summary = (run.summary ?? '').isNotEmpty
      ? run.summary!
      : l.t('steps', {
          'done': run.nodesCompleted + run.nodesFailed,
          'total': run.nodesObserved
        });
  return _base(r, c,
      kind: l.t('fetched'),
      icon: Icons.speed,
      primary: '${run.label ?? l.t('fallbackName')} · $summary',
      separator: true,
      forceLtr: false,
      body: BodyKind.workflowRun,
      data: [run]);
}

ToolCardSpec buildWorkflow(ToolCallRow r, ToolContext c) {
  final i = effectiveInput(r);
  if (r.toolName.toLowerCase() == 'getworkflowrun' &&
      r.display is OtherDisplay &&
      r.status == ToolRowStatus.success) {
    final run = WorkflowRunView.tryParse((r.display as OtherDisplay).raw);
    if (run != null) return buildGetWorkflowRun(r, c, run);
  }
  final tn = r.toolName.toLowerCase();
  if (tn == 'createworkflow' ||
      tn == 'fillworkflowhole' ||
      tn == 'fillworkflowrow' ||
      tn == 'draftworkflowrow') {
    return buildWorkflowDraftRow(r, c);
  }
  final ws = WorkflowStrings(c.l10n.locale);
  final running = r.status == ToolRowStatus.running ||
      r.status == ToolRowStatus.inputStreaming;
  if (tn == 'listworkflowruns') {
    final list = r.display is OtherDisplay
        ? WorkflowRunList.tryParse((r.display as OtherDisplay).raw)
        : null;
    final n = list?.runs.length ?? 0;
    return _base(r, c,
        kind: ws.t(running ? 'lr.listing' : 'lr.listed'),
        icon: Icons.history,
        primary: list == null
            ? ''
            : (n == 0
                ? ws.t('lr.empty')
                : ws.t(n == 1 ? 'lr.countOne' : 'lr.count', {'count': n})),
        forceLtr: false,
        body: list != null && n > 0 ? BodyKind.workflowRuns : BodyKind.code,
        data: list != null && n > 0 ? [list] : const []);
  }
  if (tn == 'resumeworkflowrun') {
    final raw =
        r.display is OtherDisplay ? (r.display as OtherDisplay).raw : null;
    final runId = raw != null &&
            (raw['kind'] == 'resume_workflow_run' ||
                raw['kind'] == 'resume-workflow-run') &&
            raw['runId'] is String
        ? raw['runId'] as String
        : null;
    return _base(r, c,
        kind: ws.t(running ? 'rr.resuming' : 'rr.label'),
        icon: Icons.replay,
        primary: runId ?? '',
        secondary: runId == null ? null : ws.t('rr.bg'),
        secondaryMono: false,
        body: BodyKind.code,
        bodyText: runId == null ? null : '',
        data: const []);
  }
  if (tn == 'getworkflowrun' &&
      (r.status == ToolRowStatus.running ||
          r.status == ToolRowStatus.inputStreaming)) {
    return _base(r, c,
        kind: WorkflowStrings(c.l10n.locale).t('fetching'),
        icon: Icons.speed,
        body: BodyKind.none);
  }
  return _base(r, c,
      kind: r.toolName.toLowerCase().contains('save')
          ? (r.status == ToolRowStatus.running
              ? 'Saving workflow'
              : 'Saved workflow')
          : (r.status == ToolRowStatus.running
              ? 'Validating workflow'
              : c.l10n.t('workflow')),
      icon: Icons.account_tree_outlined,
      detail: r.toolName,
      primary: _s(i['name'] ?? i['run_id'] ?? i['id']));
}

/// create-workflow / fill-hole rows (workflow-draft-row.tsx, workflow-fill-row.tsx).
/// Compile errors are not a failure: neutral row "N to fix · not run", script with
/// flagged line numbers, diagnostics section. Fill rows show "· <hole name>".
ToolCardSpec buildWorkflowDraftRow(ToolCallRow r, ToolContext c) {
  final l = c.l10n;
  final i = effectiveInput(r);
  final raw =
      r.display is OtherDisplay ? (r.display as OtherDisplay).raw : null;
  final fill = r.toolName.toLowerCase() != 'createworkflow';
  final fillBlock = raw?['fill'] is Map ? (raw!['fill'] as Map) : null;
  final holeName = _text(fillBlock?['name']) ??
      (i['hole'] is Map ? _text((i['hole'] as Map)['name']) : null) ??
      _text(i['hole_id']) ??
      '';
  final name = _text(i['name']) ?? '';
  final diags = <Map>[];
  if (raw != null && raw['ok'] == false && raw['diagnostics'] is List) {
    for (final d in raw['diagnostics'] as List) {
      if (d is Map) diags.add(d);
    }
  }
  // Fallback like parseCreateWorkflowDisplay: code 9099 entries are notices,
  // not errors, so they stay out of the error count.
  final errCount = raw?['errorCount'] is int
      ? raw!['errorCount'] as int
      : diags.where((d) => d['code'] != 9099).length;
  final compileErrors = diags.isNotEmpty;
  final flagged = {
    for (final d in diags)
      if (d['line'] is int && (d['line'] as int) > 0) d['line'] as int
  };
  final script = i['script'] is String ? i['script'] as String : null;
  String numbered(String s) {
    final lines = s.split('\n');
    final w = '${lines.length}'.length;
    return [
      for (var n = 0; n < lines.length; n++)
        '${flagged.contains(n + 1) ? '!' : ' '}${'${n + 1}'.padLeft(w)}  ${lines[n]}'
    ].join('\n');
  }

  String codeLabel(Object? code) {
    final n = code is int ? code : 0;
    return n >= 9001 && n <= 9099 ? l.t('wfRule', {'code': '$n'}) : 'TS$n';
  }

  final fallback = raw == null && r.status == ToolRowStatus.success
      ? _text(r.outputText)
      : null;
  final sections = <List<String>>[
    if (script != null && script.trim().isNotEmpty)
      [l.t('wfScript'), numbered(script), 'code'],
    if (compileErrors)
      [
        '${l.t('wfFeedback')} · ${l.t(errCount == 1 ? 'wfCountOne' : 'wfCount', {
              'count': '$errCount'
            })}',
        '${l.t('wfLede')}',
        'subtle'
      ],
    if (compileErrors)
      [
        '',
        '${[
          for (final d in diags)
            'L${d['line']}:C${d['column']}  ${d['message']}  ${codeLabel(d['code'])}'
        ].join('\n')}'
            '${raw?['truncated'] == true ? '\n\n${l.t('wfTrunc')}' : ''}',
        'mono'
      ],
    if (fallback != null) [l.t('secOutcome'), fallback, 'mono'],
  ];
  final inFlight = _inFlight(r.status);
  final base = _sectionCard(r, c,
      kind: l.t(fill
          ? (inFlight ? 'wfFilling' : 'wfFilled')
          : (inFlight ? 'wfValidating' : 'workflow')),
      icon: Icons.account_tree_outlined,
      primary: fill ? '· $holeName' : name,
      sections: sections);
  if (!compileErrors) return base;
  return ToolCardSpec(
    icon: base.icon,
    kindLabel: base.kindLabel,
    primaryText: base.primaryText,
    status: CardStatus.done,
    statusLabel: '${l.t(errCount == 1 ? 'wfToFixOne' : 'wfToFix', {
          'count': '$errCount'
        })} · ${l.t('wfNotRun')}',
    errorText: diags
        .map((d) => 'L${d['line']}:C${d['column']} ${d['message']}')
        .join('\n'),
    showFailureStatus: false,
    bodyKind: base.bodyKind,
    bodyData: base.bodyData,
    canToggle: true,
    hideSecondaryWhenOpen: true,
    isRunning: false,
    forceLtr: false,
  );
}

/// Safety net: every unrecognised tool.
ToolCardSpec buildFallback(ToolCallRow r, ToolContext c) => _base(r, c,
    kind: c.l10n.t('tool'),
    icon: Icons.build_outlined,
    primary: r.toolName,
    secondary: r.status == ToolRowStatus.error
        ? null
        : statusLabel(cardStatusOf(r.status), c.l10n),
    body: BodyKind.keyValue,
    data: effectiveInput(r).entries.map((e) => [e.key, _s(e.value)]).toList());

SpecBuilder builderFor(ToolFamily f) => switch (f) {
      ToolFamily.fileRead => buildRead,
      ToolFamily.fileWrite => buildEdit,
      ToolFamily.shell => buildExecute,
      ToolFamily.search => buildSearch,
      ToolFamily.webFetch => buildWebFetch,
      ToolFamily.todo => buildTodo,
      ToolFamily.goal => buildGoal,
      ToolFamily.message => buildMessage,
      ToolFamily.taskControl => buildTaskControl,
      ToolFamily.agent => buildAgent,
      ToolFamily.skill => buildSkill,
      ToolFamily.workflow => buildWorkflow,
      ToolFamily.nodeRepl => buildRepl,
      ToolFamily.askUserQuestion => buildAsk,
      ToolFamily.sessionContext => buildSession,
      ToolFamily.planGuidance => buildPlan,
      ToolFamily.switchMode => buildPlan,
      ToolFamily.mcp => buildMcp,
      ToolFamily.cua => buildCua,
      ToolFamily.submitResult => buildSubmitResult,
      ToolFamily.workflowQuestion => buildWorkflowQuestion,
      ToolFamily.escalate => buildEscalate,
      ToolFamily.toolSearch => buildToolSearch,
      ToolFamily.automation => buildAutomation,
      ToolFamily.unknown => buildFallback,
    };
