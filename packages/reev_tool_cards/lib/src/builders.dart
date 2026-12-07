import 'dart:convert';

import 'automation_cards.dart';
import 'cua.dart';
import 'workflow_runs.dart';

import 'package:material_ui/material_ui.dart';
import 'package:reev_l10n/reev_l10n.dart';

import 'identity.dart';
import 'model.dart';
import 'partial_json.dart';
import 'spec.dart';
import 'subagent_colors.dart';

String _s(Object? o) => o is String ? o : (o == null ? '' : '$o');
String _clip(String s, [int n = 200]) {
  final one = s.replaceAll(RegExp(r'\s+'), ' ').trim();
  return one.length > n ? '${one.substring(0, n)}…' : one;
}

String basename(String p) {
  final i = p.lastIndexOf(RegExp(r'[\\/]'));
  return i < 0 ? p : p.substring(i + 1);
}

/// The directory part of a file chip's secondary text: relative to the
/// workspace, with the trailing slash the reference draws ("lib/"). A file at
/// the workspace root has no directory and gets none. Read and Edit both use
/// this, so the same file is spelled the same way in both cards; before, Read
/// printed the ABSOLUTE directory (from the raw path) while Edit printed the
/// relative one without the slash, so one fact had two spellings.
String? fileChipDir(String path, String workspacePath) {
  final rel = relPath(path, workspacePath);
  final i = rel.lastIndexOf('/');
  if (i < 0) return null;
  return '${rel.substring(0, i)}/';
}

String relPath(String p, String ws) {
  if (ws.isNotEmpty && p.startsWith(ws)) {
    final r = p.substring(ws.length).replaceFirst(RegExp(r'^[\\/]'), '');
    return r.isEmpty ? p : r;
  }
  return p;
}

/// While streaming, input comes from partial JSON text. `complete` says whether
/// the text so far is all of it, and dropping that flag is how a half-arrived
/// argument got drawn as a finished one (an Edit counted "+3 -1" mid-stream
/// and "+6 -1" when the arguments finished, a TodoWrite read "1/3" then
/// "1/5").
({Map<String, Object?> value, bool complete}) inputState(ToolCallRow r) {
  if (r.status != ToolRowStatus.inputStreaming ||
      (r.inputText ?? '').isEmpty) {
    return (value: r.inputMap, complete: true);
  }
  final p = parsePartialJson(r.inputText!);
  final v = p.value;
  return (
    value: v is Map ? v.map((k, x) => MapEntry('$k', x)) : const {},
    complete: p.complete,
  );
}

Map<String, Object?> effectiveInput(ToolCallRow r) => inputState(r).value;

/// True while the model is still sending this call's arguments: what the card
/// can read is a prefix, so it must not state a count, a diff or a result.
bool inputArriving(ToolCallRow r) => !inputState(r).complete;

String statusLabel(CardStatus s, ToolStrings l) => switch (s) {
      CardStatus.pending => l.t('pending'),
      CardStatus.running => l.t('running'),
      CardStatus.done => l.t('done'),
      CardStatus.failed => l.t('failed'),
      CardStatus.stopped => l.t('stopped'),
    };

ToolCardSpec _base(
  ToolCallRow r,
  ToolContext c, {
  required String kind,
  IconData? icon,
  String primary = '',
  String? secondary,
  String? detail,
  String? detailTint,
  BodyKind body = BodyKind.text,
  String? bodyText,
  List<Object?> data = const [],
  String? diffCount,
  bool autoOpen = false,
  bool forceLtr = true,
  String? action,
  bool canToggle = true,
  bool collapseByDefault = false,
  bool hideSecondaryWhenOpen = false,
  bool secondaryMono = false,
  bool primaryMono = false,
  String? outcomeLabel,
  bool showStatusLabel = false,
  bool? failureStatus,
  bool separator = false,
  bool fileChip = false,
  String? filePath,
  AutomationSummary? automation,
}) {
  final st = cardStatusOf(r.status);
  final text = bodyText ?? r.outputText;
  return ToolCardSpec(
    icon: icon,
    kindLabel: kind,
    kindDetail: detail,
    kindDetailTint: detailTint,
    primaryText: primary,
    secondaryText: secondary,
    filePath: filePath,
    diffCount: diffCount,
    status: st,
    statusLabel: outcomeLabel ?? statusLabel(st, c.l10n),
    showStatusLabel: showStatusLabel,
    copyErrorLabel: c.l10n.generated.chatToolCallCopyError,
    copyErrorCopiedLabel: c.l10n.generated.chatToolCallCopyErrorCopied,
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
    collapseByDefault: collapseByDefault,
    hideSecondaryWhenOpen: hideSecondaryWhenOpen,
    secondaryMono: secondaryMono,
    primaryMono: primaryMono,
    separator: separator,
    fileChip: fileChip,
    automationTitle: automation?.title,
    automationCron: automation?.cronExpr,
    automationRuleUnit: automation?.ruleUnit,
    automationRuleInterval: automation?.ruleInterval,
    automationRecurring: automation?.recurring,
    showFailureStatus: failureStatus ?? r.status == ToolRowStatus.error,
    isRunning: r.status == ToolRowStatus.running,
    startedAt: r.startedAt,
  );
}

typedef SpecBuilder = ToolCardSpec Function(ToolCallRow r, ToolContext c);

ToolCardSpec buildExecute(ToolCallRow r, ToolContext c) {
  final i = effectiveInput(r);
  final arriving = inputArriving(r);
  final d = r.display is BashDisplay ? r.display as BashDisplay : null;
  final cmd = _s(i['command']).trim();
  final running = r.status == ToolRowStatus.running;
  final dispOut = d == null
      ? ''
      : [d.stdout, d.stderr].where((e) => e.isNotEmpty).join('\n');
  // The reference's precedence (execute.tsx:280-287 @82a618d4, :313-317): the live
  // preview's fullText while running, else the failure text, else the result.
  // The preview is only read while running - the host drops the key when the
  // row stops - so a finished card can never paint a stale window.
  final preview = running ? r.outputPreview : null;
  final resultText = dispOut.isNotEmpty ? dispOut : (r.outputText ?? '');
  // A failed row's visible text is its error, or the result when there is no
  // error (execute.tsx:295 @82a618d4 `failureVisibleText`).
  final failureText = r.status == ToolRowStatus.error
      ? (r.errorMessage ?? resultText)
      : null;
  final rawOut = preview?.fullText ?? failureText ?? resultText;
  // original ExecuteOutput prepends "Exit code N" for non-zero exits
  final out = (d != null && d.exitCode != null && d.exitCode != 0)
      ? '${c.l10n.t('exitCode', {'code': '${d.exitCode}'})}${rawOut.isEmpty ? '' : '\n$rawOut'}'
      : rawOut;
  var st = cardStatusOf(r.status);
  // The host's own accounting of the capture: `stdoutBytes` is what the command
  // produced, `stdoutTruncated` says the body is not all of it
  // (agent-tools/src/bash.rs:725). Without the total a bounded card and a short
  // one read the same.
  final meta = r.meta;
  final producedBytes = meta?['stdoutBytes'];
  final hostSaysTruncated = meta?['stdoutTruncated'] == true;
  final nonZero = d != null && d.exitCode != null && d.exitCode != 0;
  // original: a non-zero exit is NOT a failed card; output starts with "Exit code N"
  final failedText = failureText;
  return ToolCardSpec(
    icon: Icons.terminal,
    // original: kindLabel "Running" while running, else "Terminal"
    kindLabel: running ? c.l10n.t('running') : c.l10n.t('terminal'),
    primaryText: cmd.isEmpty ? c.l10n.t('terminal') : '',
    secondaryText: cmd.isEmpty
        ? null
        // A command whose arguments are still arriving is a prefix: say so
        // rather than drawing it as the command that will run.
        : (arriving ? '$cmd…' : cmd),
    secondaryMono: false, // original renders it as <code class=font-sans>
    hideSecondaryWhenOpen: true,
    status: st,
    // A command waiting on the approval dock has not run: without a word here
    // the row read "Terminal" over "No output.", which is the same picture a
    // command that ran and printed nothing draws.
    statusLabel: r.status == ToolRowStatus.pendingApproval
        ? c.l10n.t('awaitingApproval')
        : statusLabel(st, c.l10n),
    showStatusLabel: r.status == ToolRowStatus.pendingApproval,
    copyErrorLabel: c.l10n.generated.chatToolCallCopyError,
    copyErrorCopiedLabel: c.l10n.generated.chatToolCallCopyErrorCopied,
    bodyKind: BodyKind.execute,
    bodyText: out,
    // The drawn command line is the body's first line (the secondary is hidden
    // once the card is open), so the marker has to be here too.
    bodyData: [arriving ? '$cmd…' : cmd],
    errorText: failedText,
    showFailureStatus: st == CardStatus.failed,
    isRunning: running,
    startedAt: r.startedAt,
    truncated:
        (d?.truncated ?? false) || r.outputTruncated || hostSaysTruncated,
    truncatedBytes:
        hostSaysTruncated && producedBytes is int && producedBytes > 0
            ? producedBytes
            : null,
    forceLtr: true,
  );
}

ToolCardSpec buildRead(ToolCallRow r, ToolContext c) {
  final i = effectiveInput(r);
  final p = _s(i['file_path'] ?? i['path']);
  final running = r.status == ToolRowStatus.running ||
      r.status == ToolRowStatus.inputStreaming;
  // original: kind "Read"/"Reading", primary = file chip, secondary = path, no body
  return _base(
    r,
    c,
    kind: running ? c.l10n.t('reading') : c.l10n.t('read'),
    icon: Icons.search,
    primary: basename(p),
    secondary: fileChipDir(p, c.workspacePath),
    body: BodyKind.none,
    fileChip: true,
    filePath: p.isEmpty ? null : p,
    canToggle: false,
    // A file name is the whole row: there is nothing inside it to show.
    collapseByDefault: true,
  );
}

ToolCardSpec buildSearch(ToolCallRow r, ToolContext c) {
  if (r.toolName.toLowerCase() == 'ls') return buildLs(r, c);
  final i = effectiveInput(r);
  final q = _s(i['pattern'] ?? i['query'] ?? i['prompt']);
  final p = _s(i['path']);
  final running = r.status == ToolRowStatus.running ||
      r.status == ToolRowStatus.inputStreaming;
  // original: one full-sentence primary text, no secondary, no body
  final sentence = p.isEmpty
      ? _clip(q, 120)
      : '${_clip(q, 120)} ${relPath(p, c.workspacePath)}';
  return _base(
    r,
    c,
    kind: running ? c.l10n.t('searching') : c.l10n.t('search'),
    icon: Icons.search,
    primary: sentence,
    body: BodyKind.none,
    canToggle: false,
    // A search is a sentence; its hits live in the transcript, not in the row.
    collapseByDefault: true,
  );
}

/// LS (search_tools.rs:449-528): a directory listing. The row drew none of it - `BodyKind.none`
/// with `canToggle: false` - so a tree arrived as one summary line and the tree itself never
/// appeared anywhere. The tree is the answer, so it goes in the code body the workflow run lines
/// already use. The kind stays Search and Grep is untouched: this is LS's own branch, keyed on the
/// tool name.
ToolCardSpec buildLs(ToolCallRow r, ToolContext c) {
  final p = _s(effectiveInput(r)['path']);
  final running = r.status == ToolRowStatus.running ||
      r.status == ToolRowStatus.inputStreaming;
  return _base(
    r,
    c,
    kind: running ? c.l10n.t('searching') : c.l10n.t('search'),
    icon: Icons.search,
    primary: p.isEmpty ? '' : relPath(p, c.workspacePath),
    body: BodyKind.code,
    bodyText: r.outputText ?? '',
  );
}

ToolCardSpec buildWebFetch(ToolCallRow r, ToolContext c) {
  final i = effectiveInput(r);
  final running = r.status == ToolRowStatus.running ||
      r.status == ToolRowStatus.inputStreaming;
  // original web-fetch.tsx: canToggle=false, primary = trimmed url only
  return _base(
    r,
    c,
    kind: running ? c.l10n.t('fetching') : c.l10n.t('fetch'),
    icon: Icons.public,
    primary: _s(i['url']).trim(),
    body: BodyKind.none,
    canToggle: false,
  );
}

ToolCardSpec buildEdit(ToolCallRow r, ToolContext c) {
  final i = effectiveInput(r);
  final arriving = inputArriving(r);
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
              DiffHunk(
                oldStart: 1,
                newStart: 1,
                lines: [
                  ..._s(i['old_string'])
                      .split('\n')
                      .where((l) => _s(i['old_string']).isNotEmpty)
                      .map((l) => '-$l'),
                  ..._s(i['new_string'])
                      .split('\n')
                      .where((l) => _s(i['new_string']).isNotEmpty)
                      .map((l) => '+$l'),
                ],
              ),
            ]
          : <DiffHunk>[]);
  return _base(
    r,
    c,
    kind: kind,
    icon: Icons.edit_outlined,
    primary: basename(path),
    secondary: fileChipDir(path, c.workspacePath),
    filePath: path.isEmpty ? null : path,
    // A count or a diff built from a prefix of the arguments is a number the
    // card cannot stand behind: it moves as the text arrives. Nothing is drawn
    // until the arguments are whole.
    diffCount: arriving || (add + del) == 0 ? null : '+$add -$del',
    body: arriving ? BodyKind.none : BodyKind.diff,
    bodyText: '',
    data: arriving ? const <Object?>[] : hunks,
  );
}

ToolCardSpec buildTodo(ToolCallRow r, ToolContext c) {
  final i = effectiveInput(r);
  final arriving = inputArriving(r);
  final todos = (i['todos'] is List ? i['todos'] as List : const [])
      .whereType<Map>()
      .map(
        (m) => {
          'content': _s(m['content']),
          'status': _s(m['status']),
          'priority': _s(m['priority']),
        },
      )
      .toList();
  final done = todos.where((t) => t['status'] == 'completed').length;
  final active = todos.where((t) => t['status'] == 'in_progress').toList();
  // While the arguments are still arriving a status word is itself a prefix
  // ("pen" for "pending"), so the subject is the first item not already done.
  final arrivingSubject = todos.isEmpty
      ? ''
      : (todos.firstWhere((t) => t['status'] != 'completed',
          orElse: () => todos.first)['content']!);
  // original: kind "Todo", primary = active step title, secondary = done/total (mono)
  return _base(
    r,
    c,
    kind: c.l10n.t('todo'),
    icon: Icons.checklist,
    primary: arriving
        // The item already named is still the row's subject; the marker says the
        // list it belongs to is not all here yet.
        ? (arrivingSubject.isEmpty ? '' : '$arrivingSubject…')
        : (active.isNotEmpty
            ? active.first['content']!
            : c.l10n.t('currentTask')),
    // The list is a prefix while the arguments arrive: no count, no items.
    secondary: arriving || todos.isEmpty ? null : '$done/${todos.length}',
    secondaryMono: true,
    body: arriving ? BodyKind.none : BodyKind.todo,
    bodyText: '',
    data: arriving ? const <Object?>[] : todos,
    forceLtr: false,
  );
}

ToolCardSpec buildAgent(ToolCallRow r, ToolContext c) {
  final i = effectiveInput(r);
  final complete = r.status != ToolRowStatus.inputStreaming;
  final out = _agentOutputRecord(r);
  // The kind detail is the agent's own name, in the reference's precedence
  // (agentHelpers.ts:147-175 @82a618d4): the result's name, then the nickname, then the
  // input's. A streaming row whose input is half a JSON document has no name
  // yet and says nothing rather than claiming "general-purpose" and then
  // jumping to the real type on the next frame.
  final type = _agentKindLabel(i, out, complete);
  // The tool answers the model in prose, not JSON (agent.rs:95-138
  // `format_agent_output_for_model`): the child's own report followed by an
  // `agentId:` line and a `<usage>` block, or the async-launch paragraph. The
  // card drew no body at all, so a child that finished, a child whose report
  // says it failed, and a child that was only launched all read as one line.
  final report = agentReport(r.outputText);
  final launched = agentAsyncLaunched(r.outputText);
  final arriving = inputArriving(r);
  final name = _clip(_agentPrimaryText(i, out, c), 120);
  // original agent.tsx: label "SubAgent", agent name as kindDetail, canToggle=false,
  // whole row opens the child session (side pane / drawer on phones).
  return _base(
    r,
    c,
    kind: c.l10n.t('subagent'),
    icon: Icons.smart_toy_outlined,
    detail: type.isEmpty ? null : type,
    // The colour the profile was given in settings rides the call's own input, which the transcript
    // keeps across a reload. A profile with no colour on the call falls back to the name hash, which
    // is the colour every card drew before the input carried one.
    detailTint: type.isEmpty
        ? null
        : (subagentColorFromWire(i['color']) ?? resolveSubagentColorName(type)),
    primary: arriving && name.isNotEmpty ? '$name…' : name,
    // A background launch has said nothing yet: the row says the child is still
    // working instead of reading like a call that came back.
    outcomeLabel: launched ? c.l10n.t('running') : null,
    showStatusLabel: launched,
    body: report == null ? BodyKind.none : BodyKind.text,
    bodyText: report,
    canToggle: report != null,
    forceLtr: false,
    action: r.toolCallId,
  );
}

/// The child's own words, out of the text the Agent tool writes for the model
/// (agent.rs:95-138 `format_agent_output_for_model`): `<report>\nagentId: ...
/// (use SendMessage ...)\n<usage>...</usage>`. The report is prose, never JSON,
/// so `_agentOutputRecord` above finds nothing in production.
String? agentReport(String? outputText) {
  final t = (outputText ?? '').trim();
  if (t.isEmpty || agentAsyncLaunched(t)) return null;
  final cut = t.indexOf('\nagentId: ');
  var head = cut < 0 ? t : t.substring(0, cut);
  final usage = head.indexOf('<usage>');
  if (usage >= 0) head = head.substring(0, usage);
  final body = head.trim();
  return body.isEmpty ? null : body;
}

/// The launch paragraph, which is the tool saying the child is still working.
bool agentAsyncLaunched(String? outputText) => (outputText ?? '')
    .trimLeft()
    .startsWith('Async agent launched successfully.');

/// The result as a record, when the output text is a JSON object. The
/// reference reads the same thing through `readRecordFromUnknown`
/// (agentHelpers.ts:100-107 @82a618d4); anything unparsable is simply absent.
Map<String, dynamic>? _agentOutputRecord(ToolCallRow r) {
  final text = (r.outputText ?? '').trim();
  if (text.isEmpty) return null;
  try {
    final decoded = jsonDecode(text);
    return decoded is Map<String, dynamic> ? decoded : null;
  } on FormatException {
    return null;
  }
}

String? _firstString(Map? m, List<String> keys) {
  if (m == null) return null;
  for (final k in keys) {
    final v = m[k];
    if (v is String && v.trim().isNotEmpty) return v.trim();
  }
  return null;
}

/// agentHelpers.ts:95-120 @82a618d4: the nickname the runtime gave the child, if any.
String? _agentNickname(Map<String, dynamic> input, Map<String, dynamic>? out) =>
    _firstString(input, const ['nickname']) ??
    _firstString(out, const ['nickname']);

/// agentHelpers.ts:228-270 @82a618d4, `getAgentPrimaryText`, minus the branches our rows
/// cannot carry: the raw `_meta` record and the row's `title` are not on our
/// wire (the bridge sends toolName, input, output, status), so the chain here
/// starts at the nickname and ends at the reference's own fallback label.
String _agentPrimaryText(
    Map<String, dynamic> i, Map<String, dynamic>? out, ToolContext c) {
  final nickname = _agentNickname(i, out);
  if (nickname != null) return nickname;
  final description = _firstString(i, const ['description']);
  if (description != null) return description;
  final subagentType = _firstString(i, const ['subagent_type']);
  if (subagentType != null) return subagentType;
  final agentType = _firstString(i, const ['agent_type']);
  if (agentType != null) return agentType;
  final outDescription = _firstString(out, const ['description', 'summary', 'message']);
  if (outDescription != null) return outDescription;
  final outName = _firstString(out, const [
    'agentType',
    'agent_type',
    'subagentType',
    'subagent_type',
    'name',
    'nickname',
  ]);
  if (outName != null) return outName;
  // The reference's stable fallback term (agent.tsx:208 @82a618d4,
  // chat.toolCall.agent.fallback), so a nameless child is never a blank row.
  return c.l10n.t('chat.toolCall.agent.fallback');
}

/// agentHelpers.ts:147-175 @82a618d4, `getAgentKindLabel`. `general-purpose` is the
/// reference's own constant, shown only when the input is complete and still
/// carries no name.
String _agentKindLabel(
    Map<String, dynamic> i, Map<String, dynamic>? out, bool complete) {
  final explicit = _firstString(out, const [
        'agentType',
        'agent_type',
        'subagentType',
        'subagent_type',
        'name',
        'nickname',
      ]) ??
      _agentNickname(i, out) ??
      _firstString(i, const [
        'agentType',
        'agent_type',
        'subagent_type',
        'subagentType',
        'name',
        'nickname',
      ]);
  if (explicit != null) return explicit;
  return complete ? 'general-purpose' : '';
}

ToolCardSpec buildSkill(ToolCallRow r, ToolContext c) {
  final i = effectiveInput(r);
  final running = r.status == ToolRowStatus.running ||
      r.status == ToolRowStatus.inputStreaming;
  return _base(
    r,
    c,
    kind: running ? c.l10n.t('skillRunning') : c.l10n.t('skillRan'),
    icon: Icons.bolt,
    primary: _s(i['skill'] ?? i['name']),
    secondary: _s(i['args']).isEmpty ? null : _clip(_s(i['args']), 80),
  );
}

/// Status selection from the five opt-in reference renderers. The V4 wire
/// exposes cancelled, but no denied state; do not treat pending approval as denied.
({String? label, bool failed}) _optInStatus(ToolCallRow r, ToolContext c) {
  final l = c.l10n.generated;
  final d = r.display;
  final raw = d is OtherDisplay ? d.raw : const <String, Object?>{};
  final name = r.toolName.toLowerCase();
  final cancelled = r.status == ToolRowStatus.cancelled;
  final executionFailed = r.status == ToolRowStatus.error;
  if (name == 'taskoutput') {
    final td = d is TaskOutputDisplay ? d : null;
    final task = td?.taskStatus.trim().toLowerCase();
    final taskFailed = task == 'failed' || task == 'lost';
    final failed = !cancelled && (executionFailed || taskFailed);
    final label = executionFailed
        ? l.chatToolCallStatusFailed
        : cancelled
            ? l.chatToolCallStatusStopped
            : td?.retrievalStatus == 'not_ready'
                ? l.chatToolCallTaskOutputRunning
                : td?.retrievalStatus == 'timeout'
                    ? l.chatToolCallTaskOutputTimeout
                    : taskFailed
                        ? l.chatToolCallTaskOutputTaskFailed
                        : const ['cancelled', 'killed', 'stopped']
                                .contains(task)
                            ? l.chatToolCallTaskOutputTaskStopped
                            : task == 'pending' || task == 'running'
                                ? l.chatToolCallTaskOutputRunning
                                : task != null &&
                                        task.isNotEmpty &&
                                        task != 'completed'
                                    ? td!.taskStatus
                                    : td?.retrievalStatus == 'success'
                                        ? l.chatToolCallTaskOutputRetrieved
                                        : null;
    return (label: label, failed: failed);
  }
  Map<String, Object?>? output;
  try {
    final v = jsonDecode(r.outputText ?? '');
    if (v is Map) output = v.cast<String, Object?>();
  } catch (_) {/* A plain text result has no structured outcome. */}
  final failed = !cancelled &&
      (executionFailed ||
          ((name == 'sendmessage' || name == 'respondtocoordinator') &&
              (raw['status'] == 'failed' ||
                  (name == 'sendmessage' && output?['status'] == 'failed'))));
  return (
    label: failed
        ? l.chatToolCallStatusFailed
        : cancelled
            ? l.chatToolCallStatusStopped
            : name == 'respondtocoordinator' && raw['status'] == 'success'
                ? l.chatToolCallRespondToCoordinatorQueued
                : null,
    failed: failed
  );
}

ToolCardSpec buildMessage(ToolCallRow r, ToolContext c) {
  final i = effectiveInput(r);
  final outcome = _optInStatus(r, c);
  final sending = r.status == ToolRowStatus.running ||
      r.status == ToolRowStatus.inputStreaming;
  return _base(
    r,
    c,
    outcomeLabel: outcome.label,
    showStatusLabel: outcome.label != null,
    failureStatus: outcome.failed,
    kind: sending ? c.l10n.t('sending') : c.l10n.t('message'),
    icon: Icons.send_outlined,
    primary: _s(i['to']),
    secondary: _clip(_s(i['message']), 80),
    forceLtr: false,
  );
}

ToolCardSpec buildTaskControl(ToolCallRow r, ToolContext c) {
  final i = effectiveInput(r);
  final outcome = _optInStatus(r, c);
  final d = r.display;
  final stopD = d is TaskStopDisplay ? d : null;
  final stop = stopD != null || r.toolName.toLowerCase().contains('stop');
  return _base(
    r,
    c,
    outcomeLabel: outcome.label,
    showStatusLabel: outcome.label != null,
    failureStatus: outcome.failed,
    kind: stop ? c.l10n.t('taskStop') : c.l10n.t('task'),
    icon: Icons.assignment_outlined,
    primary: _s(i['task_id']),
    secondary: stopD == null || stopD.command.isEmpty ? null : stopD.command,
  );
}

/// Provisional builders for families whose original renderer source was not
/// available at build time (cua, submit-result, workflow question / rows).
/// They route by name and show kind + first useful input field + status; the
/// final visuals follow the original renderers once received.
ToolCardSpec _simple(
  ToolCallRow r,
  ToolContext c,
  String kind,
  IconData icon,
  List<String> keys,
) {
  final i = effectiveInput(r);
  var primary = '';
  for (final k in keys) {
    final v = _s(i[k]);
    if (v.isNotEmpty) {
      primary = v;
      break;
    }
  }
  return _base(
    r,
    c,
    kind: kind,
    icon: icon,
    primary: _clip(primary, 120),
    secondary: r.status == ToolRowStatus.error
        ? null
        : statusLabel(cardStatusOf(r.status), c.l10n),
    bodyText: r.outputText,
    forceLtr: false,
  );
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

ToolCardSpec _sectionCard(
  ToolCallRow r,
  ToolContext c, {
  required String kind,
  required IconData icon,
  required String primary,
  String? secondary,
  required List<List<String>> sections,
  bool failed = false,
  String? failTooltip,
}) {
  final st = cardStatusOf(r.status);
  return ToolCardSpec(
    icon: icon,
    kindLabel: kind,
    primaryText: primary,
    secondaryText: secondary,
    status: st,
    statusLabel: failed ? statusLabel(CardStatus.failed, c.l10n) : '',
    copyErrorLabel: c.l10n.generated.chatToolCallCopyError,
    copyErrorCopiedLabel: c.l10n.generated.chatToolCallCopyErrorCopied,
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
  final kind = l.t(
    rejected
        ? 'subRejected'
        : stopped
            ? 'subStopped'
            : submitting
                ? 'subSubmitting'
                : 'subSubmitted',
  );
  final isProse = res is String;
  final bodyText = !hasResult
      ? ''
      : isProse
          ? res
          : const JsonEncoder.withIndent('  ').convert(res);
  final preview =
      !hasResult ? null : _oneLine(res is String ? res : jsonEncode(res));
  return _sectionCard(
    r,
    c,
    kind: kind,
    icon: Icons.assignment_turned_in_outlined,
    // No result yet is a state, not a name: the kind already says "Submitting result", and the
    // literal wire name that used to stand here ("submit_result") was the Rust type printed
    // where a person reads. Empty until there is a result to summarise.
    primary: (preview == null || preview.isEmpty) ? '' : preview,
    sections: (!rejected && hasResult)
        ? [
            [l.t('secResult'), bodyText, isProse ? 'prose' : 'code'],
          ]
        : const [],
    failed: rejected,
    failTooltip: r.errorMessage ?? _text(r.outputText),
  );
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
  return _sectionCard(
    r,
    c,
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
    failTooltip: outcome,
  );
}

/// offpeak-create: the reference draws a card in place of the row, so this
/// spec is rowless. Its data is the tool's own result - {"task": {...},
/// "message": ...} from automation.rs:201-207 - and the button has no handler
/// to call, which is exactly the disabled state the reference draws at 50%.
ToolCardSpec buildOffPeak(ToolCallRow r, ToolContext c) {
  final l = c.l10n;
  final failed = r.status == ToolRowStatus.error;
  Map? task;
  final out = r.outputText?.trim() ?? '';
  if (out.startsWith('{')) {
    try {
      final m = jsonDecode(out);
      if (m is Map) {
        final t = m['task'];
        task = t is Map ? t : m;
      }
    } catch (_) {}
  }
  if (failed || task == null) {
    return ToolCardSpec(
      icon: Icons.bedtime_outlined,
      kindLabel: l.t('offpeakTitle'),
      primaryText: _oneLine(_text(r.outputText) ?? ''),
      status: cardStatusOf(r.status),
      statusLabel: failed ? statusLabel(CardStatus.failed, c.l10n) : '',
      copyErrorLabel: c.l10n.generated.chatToolCallCopyError,
      copyErrorCopiedLabel: c.l10n.generated.chatToolCallCopyErrorCopied,
      errorText: failed ? (r.errorMessage ?? _text(r.outputText)) : null,
      showFailureStatus: failed,
      bodyKind: failed ? BodyKind.code : BodyKind.none,
      bodyText: failed ? (r.outputText ?? '') : null,
      isRunning: r.status == ToolRowStatus.running,
    );
  }
  // The card must be able to locate the task it draws: without an id the
  // reference treats the output as invalid and leaves the ordinary row in place
  // (offpeak-create.tsx: the id is required), so an id-less payload takes the
  // neutral row above rather than a card that cannot open anything.
  final taskId = _text(task['offPeakTaskId']) ?? _text(task['off_peak_task_id']) ?? '';
  if (taskId.isEmpty) {
    return ToolCardSpec(
      icon: Icons.bedtime_outlined,
      kindLabel: l.t('offpeakTitle'),
      primaryText: _oneLine(_text(r.outputText) ?? ''),
      status: cardStatusOf(r.status),
      statusLabel: '',
      copyErrorLabel: c.l10n.generated.chatToolCallCopyError,
      copyErrorCopiedLabel: c.l10n.generated.chatToolCallCopyErrorCopied,
      bodyKind: BodyKind.none,
      isRunning: r.status == ToolRowStatus.running,
    );
  }
  // `title` first, as the reference reads it; `name` is the field older payloads
  // carried and stays as the fallback so those rows still get their title.
  final title = _text(task['title']) ?? _text(task['name']) ?? '';
  final pos = task['queuePosition'];
  // A position of zero or less is not a place in a queue: the reference only
  // counts a positive number and otherwise says the task is queued.
  final status = pos is num && pos > 0
      ? l.t('offpeakPosition').replaceAll('{position}', '${pos.toInt()}')
      : l.t('offpeakQueued');
  return ToolCardSpec(
    icon: Icons.bedtime_outlined,
    kindLabel: l.t('offpeakTitle'),
    status: cardStatusOf(r.status),
    statusLabel: '',
    bodyKind: BodyKind.offpeak,
    bodyData: [
      title.isEmpty ? l.t('offpeakTitle') : title,
      '$status · ${l.t('offpeakSession')}',
      l.t('offpeakOpen'),
    ],
    canToggle: false,
    rowless: true,
  );
}


/// The run's own status word, the same words the runs listing uses.
String _runStatusWord(String s, ToolStrings l) => switch (s) {
      'pending' => l.t('runPending'),
      'running' => l.t('runRunning'),
      'completed' => l.t('runCompleted'),
      'errored' => l.t('runErrored'),
      'stopped' => l.t('runStopped'),
      _ => s,
    };

/// Why a run stopped, as a word. An unknown reason prints nothing rather than
/// the raw enum.
String _runStopWord(String? s, ToolStrings l) => switch (s) {
      'user' => l.t('stopUser'),
      'model' => l.t('stopModel'),
      'provider' => l.t('stopProvider'),
      'interrupted' => l.t('stopInterrupted'),
      'superseded' => l.t('stopSuperseded'),
      _ => '',
    };

/// The run's own state, drawn the way get-workflow-run.tsx draws it: the
/// tool's summary sentence first, then the error, the result, one line of
/// status word, stop word and token spend, the log tail while the run is not
/// completed, and the two caveats the reference prints rather than swallows.
///
/// The reference's phase track, subagent roster and health line are not drawn
/// here. They are three separate components with their own layouts, and this
/// cut carries the run's own state text first; naming them keeps the next lane
/// from reading their absence as an oversight.
List<List<String>> _runBodySections(Map raw, ToolStrings l,
    {required bool failed, required bool running}) {
  final sections = <List<String>>[];
  final summary = _text(raw['summary']) ?? '';
  if (summary.isNotEmpty) sections.add(['', summary, 'prose']);
  final err = raw['error'];
  if (err is Map) {
    final code = _text(err['code']) ?? '';
    final message = _text(err['message']) ?? '';
    final line = [code, message].where((e) => e.isNotEmpty).join(': ');
    if (line.isNotEmpty) sections.add(['', line, 'error']);
  }
  final status = _text(raw['status']) ?? '';
  final result = _text(raw['result']);
  if (!failed && status == 'completed' && result != null && result.isNotEmpty) {
    var body = result;
    var kind = 'prose';
    try {
      final v = jsonDecode(result);
      if (v is Map || v is List) {
        body = const JsonEncoder.withIndent('  ').convert(v);
        kind = 'code';
      }
    } catch (_) {}
    sections.add(['', body, kind]);
  }
  if (status.isNotEmpty) {
    final words = <String>[_runStatusWord(status, l)];
    final stop = _runStopWord(_text(raw['stopReason']), l);
    if (stop.isNotEmpty) words.add(stop);
    final usage = raw['usage'];
    final tokens = usage is Map ? usage['spentTokens'] : null;
    if (tokens is num && tokens > 0) words.add(formatTokens(tokens.toInt()));
    sections.add(['', words.join(' \u00b7 '), 'subtle']);
  }
  if (status != 'completed') {
    final tail = raw['logTail'];
    if (tail is List) {
      final lines = <String>[];
      for (final e in tail) {
        if (e is! Map) continue;
        final msg = _text(e['message']) ?? '';
        if (msg.trim().isEmpty) continue;
        final at = e['at'];
        final stamp = at is num ? formatRunTime(at.toInt()) : '';
        lines.add(stamp.isEmpty ? msg : '$stamp  $msg');
      }
      if (lines.isNotEmpty) sections.add(['', lines.join('\n'), 'code']);
    }
  }
  if (raw['possiblyInterrupted'] == true) {
    sections.add(['', l.t('possiblyInterrupted'), 'subtle']);
  }
  if (raw['truncated'] == true) {
    sections.add(['', l.t('runsTruncated'), 'subtle']);
  }
  return sections;
}

/// list-workflow-runs: a history row that expands into one line per run.
/// The display payload carries the runs (tool_display.rs:581-583); without one
/// the raw output is shown in a mono block rather than an invented list.
/// GetWorkflowRun (workflow_runs.rs:154-232): one run, not a listing. The body is the tool's own
/// lines - `run <id>`, `name:`, `status:`, `stopped:`, `script:`, `session:`, `waiting at holes:`,
/// `pending questions:` - and the row drew them under the listing's label with an empty primary.
///
/// The primary is the `run_id` from the input, which the contract makes required, so nothing is
/// read out of the body - not the id, not the name that sits in a `name: ...` line. Those are
/// fields in the tool's meta (`runId`, `name`), and a card that scrapes prose today has to be
/// un-taught tomorrow. When the input is empty the primary stays empty.
///
/// The kind is still the listing's label. The word this row wants - "Run" - is in neither catalog
/// and is with the owner; when it lands this is one line, and this cut does not touch it.
ToolCardSpec buildWorkflowRun(ToolCallRow r, ToolContext c) {
  final l = c.l10n;
  final failed = r.status == ToolRowStatus.error;
  final running = _inFlight(r.status);
  // The display is the run's own report, so it is only read when the call has
  // come back and has not failed: a running row has nothing to report yet, and
  // a failed query must not keep drawing the last good display.
  final raw = !running && !failed && r.display is OtherDisplay
      ? (r.display as OtherDisplay).raw
      : null;
  final label = _text(raw?['label']) ?? '';
  final summary = _text(raw?['summary']) ?? '';
  final name =
      label.isNotEmpty ? label : (raw == null ? '' : l.t('wfFallbackName'));
  // `· name · summary`, the way the reference draws it. With no summary the
  // reference falls back to a done/total step count; that is an ICU plural and
  // ToolStrings has no plural machinery, so the tail is absent rather than
  // approximated.
  // While the call is in flight there is nothing to report yet, and the
  // reference draws no primary at all in that state rather than the id it was
  // asked about.
  final primary = running
      ? ''
      : raw == null
          ? _s(effectiveInput(r)['run_id'])
          : [
              '·',
              name,
              if (summary.isNotEmpty) '·',
              if (summary.isNotEmpty) summary
            ].join(' ');
  return ToolCardSpec(
    icon: Icons.history,
    kindLabel: l.t(running
        ? 'wfRunFetching'
        : (raw != null ? 'wfRunFetched' : 'runsTitle')),
    primaryText: primary,
    status: cardStatusOf(r.status),
    statusLabel: failed ? statusLabel(CardStatus.failed, c.l10n) : '',
    copyErrorLabel: c.l10n.generated.chatToolCallCopyError,
    copyErrorCopiedLabel: c.l10n.generated.chatToolCallCopyErrorCopied,
    // A failed run's reason is its output, and the card draws it once, in the body, under a red
    // Failed badge. The error block would draw the same string a second time underneath it.
    errorText: null,
    showFailureStatus: failed,
    // The run's own state, not the prose the tool printed. With no display
    // there is nothing structured to draw and the tool's output stands, the
    // way the reference falls back to its own text block.
    bodyKind: BodyKind.sections,
    bodyData: failed
        ? [
            ['', r.errorMessage ?? r.outputText ?? '', 'error']
          ]
        : raw == null
            ? [
                ['', r.outputText ?? '', 'code']
              ]
            : _runBodySections(raw, l, failed: failed, running: running),
    canToggle: true,
    isRunning: r.status == ToolRowStatus.running,
  );
}

/// ResumeWorkflowRun's unjoined fallback. A display is the tool's result, not
/// a workflowRun projection join. The compact joined-run card is not built here.
///
/// Display present: run id in mono, the background label and the localized hint.
/// Without a display: the input id when present and the tool's own output.
/// The four words come from the reference locale catalogs.
/// chatToolCallWorkflowResumeRun{Resuming,Label,InBackground,Hint}
/// (app_en.arb:25606, :25610, :25614, :25618; app_ar.arb:2046, :2047, :2048, :2049).
ToolCardSpec buildWorkflowResume(ToolCallRow r, ToolContext c) {
  final l = c.l10n;
  final raw =
      r.display is OtherDisplay ? (r.display as OtherDisplay).raw : null;
  final failed = r.status == ToolRowStatus.error;
  final hasDisplay = !failed && raw != null;
  final runId = _text(raw?['runId']) ?? _s(effectiveInput(r)['run_id']);
  final output = (r.outputText ?? '').trim();
  return ToolCardSpec(
    icon: Icons.history,
    kindLabel: l.t(_inFlight(r.status) ? 'wfResumeResuming' : 'wfResumeLabel'),
    primaryText: runId,
    primaryMono: true,
    status: cardStatusOf(r.status),
    statusLabel: hasDisplay
        ? l.t('wfResumeInBackground')
        : (failed ? statusLabel(CardStatus.failed, c.l10n) : ''),
    // The batch's own label ("in background") is a status word, so the card
    // has to ask for it: without this the shared gate would only ever draw the
    // failure word, and the resume card would lose the state it was added for.
    showStatusLabel: hasDisplay,
    copyErrorLabel: c.l10n.generated.chatToolCallCopyError,
    copyErrorCopiedLabel: c.l10n.generated.chatToolCallCopyErrorCopied,
    // A failed resume is the one state where the row has something to say that
    // is not the hint: the reference hands the error to the status tooltip
    // (resume-workflow-run.tsx: statusTooltip = errorText). Without it the row
    // shows a failure badge with nothing behind it.
    errorText: failed ? (r.errorMessage ?? _text(r.outputText)) : null,
    showFailureStatus: failed,
    bodyKind: hasDisplay
        ? BodyKind.text
        : (output.isEmpty ? BodyKind.none : BodyKind.code),
    bodyText: hasDisplay ? l.t('wfResumeHint') : (output.isEmpty ? null : output),
    canToggle: hasDisplay || output.isNotEmpty,
    isRunning: r.status == ToolRowStatus.running,
  );
}

ToolCardSpec buildWorkflowRuns(ToolCallRow r, ToolContext c) {
  if (r.toolName.toLowerCase() == 'getworkflowrun') {
    return buildWorkflowRun(r, c);
  }
  if (r.toolName.toLowerCase() == 'resumeworkflowrun') {
    return buildWorkflowResume(r, c);
  }
  final l = c.l10n;
  final failed = r.status == ToolRowStatus.error;
  final listing = !failed && _inFlight(r.status);
  final raw =
      r.display is OtherDisplay ? (r.display as OtherDisplay).raw : null;
  final runs = parseWorkflowRuns(raw);
  if (runs == null) {
    return ToolCardSpec(
      icon: Icons.history,
      kindLabel: l.t(listing ? 'runsListing' : 'runsTitle'),
      status: cardStatusOf(r.status),
      statusLabel: failed ? statusLabel(CardStatus.failed, c.l10n) : '',
      copyErrorLabel: c.l10n.generated.chatToolCallCopyError,
      copyErrorCopiedLabel: c.l10n.generated.chatToolCallCopyErrorCopied,
      errorText: failed ? (r.errorMessage ?? _text(r.outputText)) : null,
      showFailureStatus: failed,
      bodyKind: BodyKind.code,
      bodyText: r.outputText ?? '',
      isRunning: r.status == ToolRowStatus.running,
    );
  }
  String colourKey(String s) => switch (s) {
        'running' => 'progress',
        'completed' => 'success',
        'errored' => 'destructive',
        'stopped' => 'subtlest',
        _ => 'subtle',
      };
  final truncated = raw != null && raw['truncated'] == true;
  final n = runs.length;
  final rows = <List<String>>[
    for (final run in runs)
      [
        colourKey(run.status),
        _runStatusWord(run.status, l),
        _runStopWord(run.stopReason, l),
        run.label,
        run.runId,
        run.ownedByThisSession ? l.t('thisSession') : '',
        run.possiblyInterrupted ? l.t('possiblyInterrupted') : '',
        [
          formatRunTime(
            run.updatedAt,
            formatTime: (d) => formatTime12(d, locale: l.locale),
          ),
          formatTokens(run.spentTokens),
        ].where((e) => e.isNotEmpty).join(' · '),
      ],
    if (truncated) ['note', l.t('runsTruncated')],
  ];
  return ToolCardSpec(
    icon: Icons.history,
    kindLabel: l.t(listing ? 'runsListing' : 'runsTitle'),
    primaryText: n == 0
        ? l.t('runsNone')
        : n == 1
            ? l.t('runsOne')
            : l.t('runsN').replaceAll('{count}', '$n'),
    status: cardStatusOf(r.status),
    statusLabel: failed ? statusLabel(CardStatus.failed, c.l10n) : '',
    copyErrorLabel: c.l10n.generated.chatToolCallCopyError,
    copyErrorCopiedLabel: c.l10n.generated.chatToolCallCopyErrorCopied,
    errorText: failed ? (r.errorMessage ?? _text(r.outputText)) : null,
    showFailureStatus: failed,
    bodyKind: n == 0 ? BodyKind.none : BodyKind.runs,
    bodyData: rows,
    canToggle: n > 0,
    isRunning: r.status == ToolRowStatus.running,
  );
}

/// ask-user-question: the reference keeps this row as a record of what was
/// asked and answered, not a prompt, so it does not compete with the live
/// question dock. One block per question, the answer under it.
ToolCardSpec buildAsk(ToolCallRow r, ToolContext c) {
  final l = c.l10n;
  final i = effectiveInput(r);
  final failed = r.status == ToolRowStatus.error;
  final asking = !failed && _inFlight(r.status);
  final questions = <String>[];
  final raw = i['questions'];
  if (raw is List) {
    for (final q in raw) {
      final t = _text(q is Map ? q['question'] : q);
      if (t != null) questions.add(t);
    }
  }
  if (questions.isEmpty) {
    final t = _text(i['question']);
    if (t != null) questions.add(t);
  }
  // The host answers with {"answers": {"<question>": "a, b"}}; an answers map
  // that is present and empty means the turn continued without one.
  Map<String, Object?>? answers;
  final out = r.outputText?.trim() ?? '';
  if (out.startsWith('{')) {
    try {
      final m = jsonDecode(out);
      if (m is Map && m['answers'] is Map) {
        answers = (m['answers'] as Map).map(
          (k, v) => MapEntry('$k', v as Object?),
        );
      }
    } catch (_) {}
  }
  String? answerFor(String q) {
    final v = answers?[q];
    if (v is List) return v.isEmpty ? null : v.map((e) => '$e').join(', ');
    return _text(v);
  }

  final auto = !failed && !asking && answers != null && answers.isEmpty;
  final noAnswer = l.t(auto ? 'askNoAnswerAuto' : 'askNoAnswer');
  final n = questions.length;
  return _sectionCard(
    r,
    c,
    kind: l.t(asking ? 'askAsking' : 'askAsked'),
    icon: Icons.help_outline,
    primary: '',
    secondary: n == 0
        ? null
        : n == 1
            ? l.t('askOne')
            : l.t('askN').replaceAll('{count}', '$n'),
    sections: [
      for (final q in questions) [q, answerFor(q) ?? noAnswer, 'subtle'],
    ],
    failed: failed,
    failTooltip: r.errorMessage ?? _text(r.outputText),
  );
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
  return _sectionCard(
    r,
    c,
    kind: l.t(asking ? 'esAsking' : 'esAsked'),
    icon: Icons.help_outline,
    primary: q == null ? l.t('esName') : _oneLine(q),
    sections: [
      if (q != null) [l.t('secQuestion'), q, 'prose'],
      if (ctx != null) [l.t('secContext'), ctx, 'subtle'],
      if (ans != null) [l.t('secAnswer'), ans, 'prose'],
    ],
    failed: failed,
    failTooltip: r.errorMessage ?? _text(r.outputText),
  );
}

ToolCardSpec buildPlan(ToolCallRow r, ToolContext c) {
  final i = effectiveInput(r);
  return _base(
    r,
    c,
    kind: r.toolName.toLowerCase() == 'exitplanmode'
        ? c.l10n.t('mode')
        : c.l10n.t('plan'),
    icon: Icons.map_outlined,
    primary: _clip(_s(i['plan'] ?? i['content']), 120),
    bodyText: _s(i['plan'] ?? i['content']).isNotEmpty
        ? _s(i['plan'] ?? i['content'])
        : r.outputText,
    forceLtr: false,
  );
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
  final input = effectiveInput(r);
  // DeferredToolCall is the MCP proxy: the contract makes `name` and `input` required, and the
  // wire name belongs to the proxy rather than to the tool the user called. So when the display
  // carries no tool name, the input's `name` is the answer; without it the primary used to read
  // "Deferredtoolcall", the identifier with its first letter raised, on a card in either
  // language. A card with no summary is better than a card that names the proxy: the body still
  // holds the call and its result.
  final proxied = tool.toLowerCase() == 'deferredtoolcall';
  final fromInput = _s(input['name']).trim();
  final toolName = d?.toolName.isNotEmpty == true
      ? d!.toolName
      : proxied && fromInput.isNotEmpty
          ? fromInput
          : tool;
  final summaryOnly = r.status == ToolRowStatus.pendingApproval ||
      r.status == ToolRowStatus.cancelled;
  return _base(
    r,
    c,
    kind: c.l10n.t('mcp'),
    icon: Icons.extension_outlined,
    detail: serverLabel.isEmpty ? null : serverLabel,
    primary: proxied && toolName.toLowerCase() == 'deferredtoolcall'
        ? ''
        : formatMcpToolLabel(toolName, serverLabel),
    secondary: r.status == ToolRowStatus.cancelled ? c.l10n.t('stopped') : null,
    separator: true,
    canToggle: !summaryOnly,
    body: BodyKind.mcp,
    bodyText: r.outputText ?? '',
    data: [d?.description, input.isEmpty ? null : input],
  );
}

ToolCardSpec buildRepl(ToolCallRow r, ToolContext c) => _base(
      r,
      c,
      kind: '', // original node-repl: kindLabel null, summary text only
      icon: Icons.code,
      primary: _s(effectiveInput(r)['code']).isEmpty
          ? c.l10n.t('repl')
          : _clip(_s(effectiveInput(r)['code']), 120),
      body: BodyKind.code,
    );

ToolCardSpec buildAutomation(ToolCallRow r, ToolContext c) {
  final i = effectiveInput(r);
  // The tail card carries the title and the human schedule when the result
  // parses, so the row does not repeat the task line.
  final summary = AutomationSummary.parseCron(r.outputText);
  return _base(
    r,
    c,
    kind: c.l10n.t('automation'),
    icon: Icons.schedule,
    primary: _s(i['cron'] ?? i['schedule']),
    secondary: summary == null ? _clip(_s(i['task']), 80) : null,
    automation: summary,
  );
}

ToolCardSpec buildWorkflow(ToolCallRow r, ToolContext c) {
  final i = effectiveInput(r);
  final tn = r.toolName.toLowerCase();
  if (tn == 'createworkflow' ||
      tn == 'fillworkflowhole' ||
      tn == 'fillworkflowrow' ||
      tn == 'draftworkflowrow') {
    return buildWorkflowDraftRow(r, c);
  }
  // ListSavedWorkflows (saved_workflow_tools.rs:263-296): the answer is the list itself, one
  // line per saved workflow ("- name (scope): description. When to use: ... Args: ..."), or the
  // empty-state sentence when there are none. This row used to fall through to the shared
  // `detail: r.toolName` below, so the chip under the kind read "ListSavedWorkflows" - an
  // English wire identifier printed on a card in either language. Nothing else in the row says
  // more than the body does: the input is `{}` and the display carries nothing, so the body is
  // the card.
  //
  // The count is not counted out of the body. The same body can hold a second list - "These
  // saved files could not be read:" followed by "- path: reason" lines - so counting "- " lines
  // would need to know where the first list ends, and a description that wrapped onto a line
  // beginning with "- " would inflate it. A count that is silently wrong is worse than no count
  // at all. So it comes from meta, which is the tool's own list, and it is absent whenever meta
  // is absent - after a reload, or when the answer was large enough to lose the 8 KiB stash
  // (model.dart's note on `meta`). The chip disappears; the row does not change.
  //
  // Code body, not prose: the answer is English tool output, and in an Arabic card a prose body
  // inherits the RTL paragraph direction and moves each line's leading "- " to the other end
  // ("deploy (project): ... required) -"). The same body the workflow run lines use keeps the
  // lines as the tool wrote them.
  // chatToolCallWorkflowListListing / ListListed, app_en.arb:24747, :24751;
  // app_ar.arb:1988, :1989. This patch changes header words only. The body
  // remains the tool's own output, including its empty-state sentence.
  // SaveWorkflow (save-workflow.tsx: SaveWorkflowToolCallBlock). The row is the record of a
  // decision already made - the name, the overwrite mark, and behind the toggle what was
  // written where. This gate carries no display payload: the normalized input is the whole
  // content, and path / overwrite / scope are facts the parser computed rather than claims the
  // model made, which is why they are read from the input and not from any prose.
  if (tn == 'saveworkflow') {
    return buildSaveWorkflow(r, c);
  }
  // ListSavedWorkflows (saved_workflow_tools.rs:263-296; list-saved-workflows-presentation.tsx:
  // ListSavedWorkflowsPresentation). The answer is the saved list itself: one row per workflow -
  // its name, its scope, its description, the arguments it takes - and the files that could not
  // be read after them. The body used to be the tool's own text, which put the whole listing in a
  // mono block and left a chip to carry a count scraped from meta; the display carries the list,
  // so the card draws it.
  if (tn == 'listsavedworkflows') {
    return buildSavedWorkflowList(r, c);
  }
  // SaveWorkflow, AmendWorkflow and EvalWorkflowSnippet land here, and the chip used to be
  // `r.toolName` - the wire identifier, printed under the kind in either language, so an Arabic
  // card carried the English word "SaveWorkflow". A wire name is an identifier, not a label: the
  // reader of the card is being told which Rust type answered. The chip stays empty until the
  // owner names the action (Save / Amend / Script would all need a word in both catalogs), and
  // empty is honest in the meantime - the primary already says which workflow, and the body is
  // the tool's own output.
  return _base(
    r,
    c,
    kind: r.status == ToolRowStatus.running
        ? c.l10n.t('wfValidating')
        : c.l10n.t('workflow'),
    icon: Icons.account_tree_outlined,
    primary: _s(i['name'] ?? i['run_id'] ?? i['id']),
  );
}

/// ListSavedWorkflows (list-saved-workflows-presentation.tsx: ListSavedWorkflowsPresentation).
/// One row per saved workflow: the name heads the row, then the scope, the description and the
/// arguments it takes. Files that could not be read follow, each on its own line - the reference
/// keeps them visible on purpose rather than dropping them silently.
///
/// The count is the summary line, as the reference draws it, and the empty sentence takes its
/// place on a host with none. Without a display the row keeps the tool's own text and a count
/// from meta, which is the state every reloaded row is in.
ToolCardSpec buildSavedWorkflowList(ToolCallRow r, ToolContext c) {
  final g = c.l10n.generated;
  final failed = r.status == ToolRowStatus.error;
  final raw =
      r.display is OtherDisplay ? (r.display as OtherDisplay).raw : null;
  final workflows = <Map>[];
  if (raw != null && raw['workflows'] is List) {
    for (final w in raw['workflows'] as List) {
      if (w is Map) workflows.add(w);
    }
  }
  final invalid = <Map>[];
  if (raw != null && raw['invalid'] is List) {
    for (final v in raw['invalid'] as List) {
      if (v is Map) invalid.add(v);
    }
  }
  final sections = <List<String>>[];
  if (raw != null) {
    for (final w in workflows) {
      final name = _text(w['name']) ?? '';
      if (name.isEmpty) continue;
      final scope = _text(w['scope']) ?? '';
      final lines = <String>[];
      // The reference tags a global workflow with a short "Global" badge. Neither catalog has
      // that short word - the global string is the full sentence - so a global row carries the
      // sentence on its own line and a project row carries the project word.
      if (scope == 'global') {
        lines.add(g.chatToolCallWorkflowSaveScopeGlobal);
      } else if (scope == 'project') {
        lines.add(g.chatPermissionWorkflowSavedScopeProject);
      } else if (scope.isNotEmpty) {
        lines.add(scope);
      }
      final description = _text(w['description']);
      if (description != null && description.isNotEmpty) lines.add(description);
      final args = <String>[];
      if (w['argNames'] is List) {
        for (final a in w['argNames'] as List) {
          if (a is String && a.isNotEmpty) args.add(a);
        }
      }
      if (args.isNotEmpty) lines.add(args.join(' \u00b7 '));
      sections.add([name, lines.join('\n'), 'prose']);
    }
    // The invalid-list header stays absent by the owner's earlier call; each unread file still
    // says which one it is and why, on its own line.
    for (final v in invalid) {
      final path = _text(v['path']) ?? '';
      if (path.isEmpty) continue;
      final reason = _text(v['reason']);
      sections.add(
          ['', reason == null || reason.isEmpty ? path : '$path: $reason', 'error']);
    }
  } else if (!failed) {
    final out = r.outputText ?? '';
    if (out.trim().isNotEmpty) sections.add(['', out, 'code']);
  }
  final metaCount = _savedWorkflowCount(r.meta);
  return ToolCardSpec(
    icon: Icons.account_tree_outlined,
    kindLabel: c.l10n.t(_inFlight(r.status) ? 'wfSavedListing' : 'wfSavedListed'),
    primaryText: failed && workflows.isEmpty
        ? ''
        : (raw != null
            ? (workflows.isEmpty
                ? g.chatToolCallWorkflowListEmpty
                : g.chatToolCallWorkflowListCount(workflows.length))
            : ''),
    // A count read from meta stays on the chip: it is enrichment, and a row that
    // gains it must not change the fields the row identifies itself by. The
    // summary line's count is the display's own list length, which is the
    // reference's placement.
    kindDetail: raw == null ? metaCount : null,
    status: cardStatusOf(r.status),
    statusLabel: '',
    copyErrorLabel: g.chatToolCallCopyError,
    copyErrorCopiedLabel: g.chatToolCallCopyErrorCopied,
    errorText: failed ? (r.errorMessage ?? _text(r.outputText)) : null,
    showFailureStatus: failed,
    bodyKind: BodyKind.sections,
    bodyData: sections,
    canToggle: sections.isNotEmpty,
    isRunning: r.status == ToolRowStatus.running,
  );
}

/// The number of saved workflows the tool reported, or null when it did not report one.
///
/// Only a list is a count: `{"workflows": "3"}` and `{"workflows": null}` are shapes the
/// tool does not send, and a wrong-typed field is not evidence of three of anything. Every
/// other value leaves the chip empty, which is the state the row has after a reload anyway.
String? _savedWorkflowCount(Map<String, Object?>? meta) {
  final list = meta?['workflows'];
  return list is List ? '${list.length}' : null;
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
  // No hole_id fallback. The name lives in the display's `fill` block, which
  // the tool writes from the resolved hole on every outcome; while the body
  // streams there is no display, and the reference's streaming state is a
  // shimmer with no name at all. Falling back to the row's own hole_id titled
  // the row "Filling hole · h1", which is the site-id titling the spec records
  // from the first live chain test.
  final holeName = _text(fillBlock?['name']) ??
      (i['hole'] is Map ? _text((i['hole'] as Map)['name']) : null) ??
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
      if (d['line'] is int && (d['line'] as int) > 0) d['line'] as int,
  };
  final script = i['script'] is String ? i['script'] as String : null;
  String numbered(String s) {
    final lines = s.split('\n');
    final w = '${lines.length}'.length;
    return [
      for (var n = 0; n < lines.length; n++)
        '${flagged.contains(n + 1) ? '!' : ' '}${'${n + 1}'.padLeft(w)}  ${lines[n]}',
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
        'subtle',
      ],
    if (compileErrors)
      [
        '',
        '${[
          for (final d in diags)
            'L${d['line']}:C${d['column']}  ${d['message']}  ${codeLabel(d['code'])}'
        ].join('\n')}'
            '${raw?['truncated'] == true ? '\n\n${l.t('wfTrunc')}' : ''}',
        'mono',
      ],
    if (fallback != null) [l.t('secOutcome'), fallback, 'mono'],
  ];
  final inFlight = _inFlight(r.status);
  final base = _sectionCard(
    r,
    c,
    kind: l.t(
      fill
          ? (inFlight ? 'wfFilling' : 'wfFilled')
          : (inFlight ? 'wfValidating' : 'workflow'),
    ),
    icon: Icons.account_tree_outlined,
    primary: fill ? (holeName.isEmpty ? '' : '· $holeName') : name,
    sections: sections,
  );
  if (!compileErrors) return base;
  return ToolCardSpec(
    icon: base.icon,
    kindLabel: base.kindLabel,
    primaryText: base.primaryText,
    // A script that did not compile did not run. The row stays neutral about
    // blame (the fix is the model's, not a tool failure) but it must not wear
    // the finished state, and the label built below was never drawn because
    // neither showStatusLabel nor showFailureStatus was set.
    status: CardStatus.pending,
    showStatusLabel: true,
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

// ---------------------------------------------------------------------------
// Our own tools: no reference renderer exists for any of these, so each family
// gets a card here in the same summary-row language as the ported families
// above - a kind label, the call's own words, and the tool's output as the body.
// ---------------------------------------------------------------------------

int? _firstInt(String? text, RegExp re) {
  final m = re.firstMatch(text ?? '');
  return m == null ? null : int.tryParse(m.group(1) ?? '');
}

/// CodeSearch (semantic.rs): the head of the text already states mode, hits and
/// files ("CodeSearch "q" (hybrid): 3 result(s) from 12 files / 800 chunks"), so
/// the summary repeats those as counts instead of a second sentence.
ToolCardSpec buildCodeSearch(ToolCallRow r, ToolContext c) {
  final i = effectiveInput(r);
  final q = _s(i['query']).trim();
  final mode = _s(i['mode']).trim();
  final text = r.outputText ?? '';
  final hits = _firstInt(text, RegExp(r'(\d+)\s+result'));
  final files = _firstInt(text, RegExp(r'from\s+(\d+)\s+files'));
  final bits = <String>[
    if (mode.isNotEmpty) mode,
    if (hits != null) '$hits ${c.l10n.t(hits == 1 ? 'result1' : 'resultN')}',
    if (files != null) '$files ${c.l10n.t(files == 1 ? 'file1' : 'fileN')}',
  ];
  return _base(
    r,
    c,
    kind: _inFlight(r.status)
        ? c.l10n.t('codeSearching')
        : c.l10n.t('codeSearch'),
    icon: Icons.search,
    primary: _clip(q, 120),
    secondary: bits.isEmpty ? null : bits.join(' · '),
    forceLtr: false,
  );
}

/// RepoMap: the call's own words are the directory and the focus terms; the body
/// is the outline itself.
ToolCardSpec buildRepoMap(ToolCallRow r, ToolContext c) {
  final i = effectiveInput(r);
  final p = _s(i['path']).trim();
  final focus = (i['focus'] is List ? i['focus'] as List : const [])
      .whereType<String>()
      .map((e) => e.trim())
      .where((e) => e.isNotEmpty)
      .toList();
  final where = p.isNotEmpty
      ? relPath(p, c.workspacePath)
      : (c.workspacePath.isEmpty ? '.' : basename(c.workspacePath));
  return _base(
    r,
    c,
    kind: _inFlight(r.status) ? c.l10n.t('repoMapping') : c.l10n.t('repoMap'),
    icon: Icons.account_tree_outlined,
    primary: where,
    secondary: focus.isEmpty ? null : _clip(focus.join(', '), 80),
    forceLtr: false,
  );
}

ToolCardSpec buildSessionSearch(ToolCallRow r, ToolContext c) {
  final i = effectiveInput(r);
  final q = _s(i['query']).trim();
  final role = _s(i['role']).trim();
  final bits = <String>[
    if (_s(i['scope']) == 'this') c.l10n.t('scopeThis'),
    if (role.isNotEmpty) role,
  ];
  return _base(
    r,
    c,
    kind: _inFlight(r.status)
        ? c.l10n.t('sessionSearching')
        : c.l10n.t('sessionSearch'),
    icon: Icons.history,
    primary: _clip(q, 120),
    secondary: bits.isEmpty ? null : bits.join(' · '),
    forceLtr: false,
  );
}

/// ReadSessionContext (read-session-context.tsx: ReadSessionContextToolCallBlock). The card
/// answers two questions - what was asked, and what came back - so the body is two labelled
/// sections, and the summary line carries the query with the session id beside it. The strategy
/// word used to sit there instead; it is the tool's own bookkeeping and the reference never
/// prints it.
///
/// The result text is the records the tool found, lifted out of the envelope by
/// [_sessionContextBody]; anything that does not parse falls back to the output as it stands. A
/// failed call shows the error in the Result section, which is where the reference puts it, and
/// an empty result says so in the catalog's words rather than leaving a blank panel.
ToolCardSpec buildSessionContext(ToolCallRow r, ToolContext c) {
  final g = c.l10n.generated;
  final i = effectiveInput(r);
  final failed = r.status == ToolRowStatus.error;
  final q = _s(i['query']).trim();
  var sessionId = _s(i['sessionId']).trim();
  if (sessionId.isEmpty) sessionId = _s(i['session_id']).trim();
  if (sessionId.isEmpty) sessionId = _sessionContextId(r.outputText) ?? '';
  final result = failed
      ? (r.errorMessage ?? _s(r.outputText))
      : (_sessionContextBody(r.outputText) ?? _s(r.outputText));
  final sections = <List<String>>[];
  if (q.isNotEmpty) {
    sections.add([g.chatToolCallSessionContextQuery, q, 'prose']);
  }
  sections.add([
    g.chatToolCallSessionContextResult,
    result.trim().isEmpty
        ? g.chatToolCallSessionContextNoResult
        : result,
    'prose',
  ]);
  return ToolCardSpec(
    icon: Icons.forum_outlined,
    kindLabel: _inFlight(r.status)
        ? g.chatToolCallSessionContextReading
        : g.chatToolCallKindSessionContext,
    primaryText: q.isNotEmpty ? q : g.chatToolCallSessionContextTitle,
    secondaryText: sessionId.isEmpty ? null : sessionId,
    status: cardStatusOf(r.status),
    statusLabel: '',
    copyErrorLabel: g.chatToolCallCopyError,
    copyErrorCopiedLabel: g.chatToolCallCopyErrorCopied,
    errorText: failed ? (r.errorMessage ?? _text(r.outputText)) : null,
    showFailureStatus: failed,
    bodyKind: BodyKind.sections,
    bodyData: sections,
    canToggle: true,
    isRunning: r.status == ToolRowStatus.running,
    forceLtr: false,
  );
}

/// The session id the envelope reports, for the row that carries no input of its own.
String? _sessionContextId(String? output) {
  final out = output?.trim() ?? '';
  if (!out.startsWith('{')) return null;
  try {
    final envelope = jsonDecode(out);
    if (envelope is! Map) return null;
    final id = _s(envelope['sessionId'] ?? envelope['session_id']).trim();
    return id.isEmpty ? null : id;
  } catch (_) {
    return null;
  }
}

/// The records the tool found, as the body.
///
/// ReadSessionContext returns an envelope whose `content` is itself a JSON
/// string holding `records` (session_context.rs:846-866). Rendering the
/// envelope shows the user the wire - braces, and the records as an escaped
/// quoted string - so the records are lifted out and rendered as text. Anything
/// that does not parse falls back to null, which leaves the raw output as the
/// body exactly as before.
String? _sessionContextBody(String? output) {
  final out = output?.trim() ?? '';
  if (!out.startsWith('{')) return null;
  try {
    final envelope = jsonDecode(out);
    if (envelope is! Map) return null;
    final content = envelope['content'];
    final inner = content is String ? jsonDecode(content) : content;
    if (inner is! Map) return null;
    final records = inner['records'];
    if (records is! List) return null;
    final lines = <String>[];
    for (final rec in records) {
      if (rec is! Map) continue;
      final text = _s(rec['text']).trim();
      if (text.isEmpty) continue;
      final role = _s(rec['role']).trim();
      lines.add(role.isEmpty ? text : '$role: $text');
    }
    return lines.isEmpty ? null : lines.join('\n\n');
  } catch (_) {
    return null;
  }
}

/// Recall: restores a tool result the engine cleared from the context, by id.
ToolCardSpec buildRecall(ToolCallRow r, ToolContext c) {
  final i = effectiveInput(r);
  final offset = i['offset'];
  final id = _s(i['id']).trim();
  // The id is a content hash of the cleared text (cscontext.rs:63-67 `Store::put`
  // returns `hash12(text)`; :635 files it under that hash), so it names nothing a
  // reader knows - but it is the only durable link back to the tombstone they
  // scrolled past. It stays on the row as a reference token, in mono, and the
  // headline comes from the record itself.
  final sec = <String>[
    if (id.isNotEmpty) id,
    if (offset is num && offset != 0) '${c.l10n.t('offset')} $offset',
  ].join(' \u00b7 ');
  return _base(
    r,
    c,
    kind: _inFlight(r.status) ? c.l10n.t('recalling') : c.l10n.t('recall'),
    icon: Icons.restore,
    primary: _recordHeadline(r.outputText ?? ''),
    secondary: sec.isEmpty ? null : sec,
    secondaryMono: true,
  );
}

/// The first line of a restored record that has a letter in it, clipped.
///
/// A cleared result is whatever the tool returned - a file, JSON, a log - so its
/// first line can be "{" or "---", and a headline of "{" is worse than none. The
/// rule is a heuristic and is meant to be read as one: the first line that could
/// be read as words wins, and a record with no such line gets no headline.
String _recordHeadline(String text) {
  for (final line in const LineSplitter().convert(text)) {
    final t = line.trim();
    if (t.isEmpty) continue;
    if (RegExp(r'\p{L}', unicode: true).hasMatch(t)) return _clip(t, 120);
  }
  return '';
}

/// Browser (Android WebView): one command per call, `{"command": {"method": ...}}`.
/// The call says which command and, when it takes one, which url; the body is
/// the executor's JSON result, which is what the tool returns as its text.
ToolCardSpec buildBrowser(ToolCallRow r, ToolContext c) {
  final cmd = effectiveInput(r)['command'];
  final m = cmd is Map ? cmd : const {};
  final method = _s(m['method']).trim();
  final url = _s(m['url']).trim();
  return _base(
    r,
    c,
    kind: c.l10n.t('browser'),
    icon: Icons.public,
    // The url is the only thing on this row a person reads; the method is a wire
    // command name (36 of them - see wire_value_labels_test.dart, which lists
    // them and is why this row does not print one) and a catalog of them would
    // be a table nobody reads. What the command did is in the body.
    primary: url.isNotEmpty ? _clip(url, 120) : '',
  );
}

ToolCardSpec buildDoctor(ToolCallRow r, ToolContext c) {
  final check = _s(effectiveInput(r)['check']).trim();
  return _base(
    r,
    c,
    kind: c.l10n.t('doctor'),
    icon: Icons.medical_services_outlined,
    primary: check.isEmpty ? c.l10n.t('allChecks') : check,
    forceLtr: false,
  );
}

ToolCardSpec buildProviders(ToolCallRow r, ToolContext c) {
  if (r.toolName.toLowerCase() == 'listmodels') return buildModelCatalog(r, c);
  final i = effectiveInput(r);
  final action = _s(i['action']).trim();
  final id = _s(i['id']).trim();
  return _base(
    r,
    c,
    kind: c.l10n.t('providers'),
    icon: Icons.dns_outlined,
    primary: [action, if (id.isNotEmpty) id].join(' · '),
    forceLtr: false,
  );
}

/// ListModels (catalog.rs:367-410). The tool answers inside its own envelope - `<models
/// count="N">`, one line per model, `</models>` - and the row drew the envelope as prose, which
/// is the one part of that answer nobody asked to read. The count it carries goes to the detail
/// chip, which was empty; the lines stay exactly as the tool wrote them.
///
/// `[current]` and `[disabled: reason]` are left in the lines on purpose. They are the fields
/// ListModels already returns in meta (`current`, `reasoningLevels`, `disabledReason`), so the
/// card that should read them is the one that gets meta, not a regex here: parsing them out of
/// prose today means un-teaching it tomorrow.
///
/// The kind is still the providers label. The word this row wants - "Models" - is not in either
/// catalog yet and is with the owner; when it lands this is a one-line change, and this cut does
/// not touch it.
// chatToolCallWorkflowModelsListing / ModelsListed, app_en.arb:24759, :24763;
// app_ar.arb:1991, :1992. A failed call still says the listed word, as the reference does:
// the red badge carries the failure, and the reference has no third word for it.
ToolCardSpec buildModelCatalog(ToolCallRow r, ToolContext c) {
  final g = c.l10n.generated;
  final failed = r.status == ToolRowStatus.error;
  final raw =
      r.display is OtherDisplay ? (r.display as OtherDisplay).raw : null;
  final models = <Map>[];
  final listed = raw != null && raw['models'] is List;
  if (listed) {
    for (final m in raw['models'] as List) {
      if (m is Map) models.add(m);
    }
  }
  final current = _text(raw?['current']);
  final sections = <List<String>>[];
  if (models.isNotEmpty) {
    // Grouped by provider in the order the host registered them, which is the
    // order the reference keeps: the card does not re-sort a catalog.
    final order = <String>[];
    final byProvider = <String, List<Map>>{};
    for (final m in models) {
      final pid = _text(m['providerId']) ?? '';
      if (!byProvider.containsKey(pid)) {
        byProvider[pid] = <Map>[];
        order.add(pid);
      }
      byProvider[pid]!.add(m);
    }
    for (final pid in order) {
      final group = byProvider[pid]!;
      String? label;
      for (final m in group) {
        final l = _text(m['providerLabel']);
        if (l != null && l.isNotEmpty) {
          label = l;
          break;
        }
      }
      final lines = <String>[];
      for (final m in group) {
        final id = _text(m['modelId']) ?? _text(m['id']) ?? '';
        final parts = <String>[id];
        if (current != null && _text(m['id']) == current) {
          parts.add(g.chatToolCallWorkflowModelsCurrent);
        }
        final disabled = _text(m['disabledReason']);
        if (disabled != null && disabled.isNotEmpty) parts.add(disabled);
        final window = m['contextWindow'];
        if (window is num) parts.add(_contextWindow(window.toInt()));
        lines.add(parts.join(' \u00b7 '));
      }
      sections.add([
        label ?? g.chatToolCallWorkflowModelsProvider,
        lines.join('\n'),
        'code',
      ]);
    }
    if (raw?['truncated'] == true) {
      sections.add(['', g.chatToolCallWorkflowModelsTruncated, 'subtle']);
    }
  } else if (raw == null && !failed) {
    // No display: the tool's own lines stand, envelope removed. This is the
    // path a reloaded row takes, and the one every older session is on.
    final out = _modelsLines(r.outputText ?? '');
    if (out.isNotEmpty) sections.add(['', out, 'code']);
  }
  return ToolCardSpec(
    icon: Icons.dns_outlined,
    kindLabel: c.l10n.t(_inFlight(r.status) ? 'modelsListing' : 'modelsListed'),
    // The count is the primary, as the reference draws it; a host with no
    // models says so there rather than opening an empty card. On a failed call
    // neither word goes on the row: a count of nothing and "no models are
    // configured" are both false things to say about a catalog it could not
    // read. The failure badge and the error tooltip carry what happened.
    primaryText: failed && models.isEmpty
        ? ''
        : (listed
            ? (models.isEmpty
                ? g.chatToolCallWorkflowModelsEmpty
                : g.chatToolCallWorkflowModelsCount(models.length))
            : ''),
    errorText: failed ? (r.errorMessage ?? _text(r.outputText)) : null,
    showFailureStatus: failed,
    status: cardStatusOf(r.status),
    statusLabel: '',
    copyErrorLabel: g.chatToolCallCopyError,
    copyErrorCopiedLabel: g.chatToolCallCopyErrorCopied,
    bodyKind: BodyKind.sections,
    bodyData: sections,
    canToggle: sections.isNotEmpty,
    isRunning: r.status == ToolRowStatus.running,
  );
}

/// A context window as the reference reads it: exact below a thousand, whole K
/// below a million, and M with one decimal only when it is not whole. The
/// column is for comparing sizes at a glance, not for counting tokens.
String _contextWindow(int n) {
  if (n < 1000) return '$n';
  if (n < 1000000) return '${(n / 1000).round()}K';
  final m = n / 1000000;
  return m == m.roundToDouble() ? '${m.round()}M' : '${m.toStringAsFixed(1)}M';
}

/// SaveWorkflow (save-workflow.tsx: SaveWorkflowToolCallBlock). Deliberately short: the name on
/// the summary line, the overwrite mark beside it, and the rest behind the toggle. The full
/// content - landing path, scope, argument table, script - belongs to the confirmation window,
/// where the decision is actually made; this card is the line recorded after it.
///
/// The name is the input's `name`, and the fallback word is the catalog's own, so an unnamed row
/// still says something true. `overwrite` is read as `== true`: a missing field cannot assert
/// that a file is already there, which is the reference's own reason for the same test.
///
/// Two things the reference draws that this side has no word for, and so does not draw: the
/// short "Global" badge beside the overwrite badge (our catalog's global scope string is the
/// full sentence, which is a scope row value, not a badge label), and the per-row mono/warning
/// treatment of the badges themselves. The scope still reaches the reader, on the Scope row.
ToolCardSpec buildSaveWorkflow(ToolCallRow r, ToolContext c) {
  final g = c.l10n.generated;
  final i = effectiveInput(r);
  final failed = r.status == ToolRowStatus.error;
  final name = _text(i['name']) ?? '';
  final description = _text(i['description']);
  final whenToUse = _text(i['whenToUse']);
  final path = _text(i['path']);
  final scope = _text(i['scope']) ?? '';
  final shadowing = _text(i['shadowing']) ?? '';
  final sections = <List<String>>[];
  if (description != null && description.isNotEmpty) {
    sections.add(['', description, 'prose']);
  }
  // The scope row sits above the path, as the reference orders it.
  if (scope == 'global') {
    sections.add([
      g.chatToolCallWorkflowSaveScopeLabel,
      g.chatToolCallWorkflowSaveScopeGlobal,
      'subtle',
    ]);
  } else if (scope == 'project') {
    sections.add([
      g.chatToolCallWorkflowSaveScopeLabel,
      g.chatToolCallWorkflowSaveScopeProject,
      'subtle',
    ]);
  }
  if (shadowing == 'hides_global') {
    sections.add(['', g.chatToolCallWorkflowSaveScopeHidesGlobal, 'subtle']);
  } else if (shadowing == 'hidden_by_project') {
    sections.add(['', g.chatToolCallWorkflowSaveScopeHiddenByProject, 'subtle']);
  }
  if (path != null && path.isNotEmpty) {
    sections.add([g.chatPermissionWorkflowSavePath, path, 'code']);
  }
  if (whenToUse != null && whenToUse.isNotEmpty) {
    sections.add([g.chatPermissionWorkflowSaveWhenToUse, whenToUse, 'prose']);
  }
  return ToolCardSpec(
    icon: Icons.save_outlined,
    kindLabel: _inFlight(r.status)
        ? g.chatToolCallWorkflowSaveSaving
        : g.chatToolCallWorkflowSaveSaved,
    kindDetail: i['overwrite'] == true ? g.chatToolCallWorkflowSaveOverwrite : null,
    primaryText: name.isNotEmpty ? name : g.chatToolCallWorkflowFallbackName,
    status: cardStatusOf(r.status),
    statusLabel: '',
    copyErrorLabel: g.chatToolCallCopyError,
    copyErrorCopiedLabel: g.chatToolCallCopyErrorCopied,
    errorText: failed ? (r.errorMessage ?? _text(r.outputText)) : null,
    showFailureStatus: failed,
    bodyKind: BodyKind.sections,
    bodyData: sections,
    canToggle: sections.isNotEmpty,
    isRunning: r.status == ToolRowStatus.running,
  );
}

/// The number of entries the display lists under [key], or null when the row has no display.
///
/// The count used to be scraped out of the tool's own envelope (`<models count="N">`). The
/// display carries the list itself, so the count is its length: a chip that cannot disagree
/// with the rows the card drew. With no display there is no count, which is the state the row
/// is in after a reload anyway.
String? _displayCount(ToolCallRow r, String key) {
  final raw =
      r.display is OtherDisplay ? (r.display as OtherDisplay).raw : null;
  final list = raw?[key];
  return list is List ? '${list.length}' : null;
}

/// The same answer without the envelope: the opening tag and the closing tag are the tool's
/// framing, and every line between them is the answer, verbatim.
String _modelsLines(String raw) {
  final lines = raw.split('\n');
  final out = <String>[];
  for (var i = 0; i < lines.length; i++) {
    final t = lines[i].trim();
    if (i == 0 && RegExp(r'^<models count="\d+">$').hasMatch(t)) continue;
    if (t == '</models>') continue;
    out.add(lines[i]);
  }
  return out.join('\n').trim();
}

ToolCardSpec buildHarness(ToolCallRow r, ToolContext c) {
  final i = effectiveInput(r);
  final action = _s(i['action']).trim();
  final tool = i['tool'] is Map ? i['tool'] as Map : const {};
  final target = _s(i['rule']).isNotEmpty
      ? _s(i['rule'])
      : _s(tool['name']).isNotEmpty
          ? _s(tool['name'])
          : _s(i['name']);
  final ruleKind = _s(i['kind']).trim();
  return _base(
    r,
    c,
    kind: c.l10n.t('harness'),
    icon: Icons.tune,
    primary: target.isEmpty ? action : '$action · ${_clip(target, 80)}',
    secondary: ruleKind.isEmpty ? null : ruleKind,
    forceLtr: false,
  );
}

/// The Db family (db_tools.rs): one card, the tool name as the kind detail, the
/// call's identifying input as the summary, the table text as the body.
ToolCardSpec buildDb(ToolCallRow r, ToolContext c) {
  final i = effectiveInput(r);
  final (String primary, String? secondary) =
      switch (r.toolName.toLowerCase()) {
    'dbquery' => (_clip(_s(i['sql']), 120), null),
    'dbschema' => (_s(i['scope']).trim(), null),
    'dbsearch' => (
        _clip(_s(i['query']), 120),
        _s(i['entityType']).isEmpty ? null : _s(i['entityType']),
      ),
    'dbprofile' => (
        _s(i['entityId']),
        _s(i['entityType']).isEmpty ? null : _s(i['entityType']),
      ),
    'dblookup' => (
        _clip(_s(i['value']).isNotEmpty ? _s(i['value']) : _s(i['id']), 120),
        _s(i['entityType']).isEmpty ? null : _s(i['entityType']),
      ),
    'dbrelation' => ('${_s(i['fromTable'])} → ${_s(i['toTable'])}', null),
    'dbstatus' => (
        _s(i['entityType']).isEmpty
            ? c.l10n.t('database')
            : _s(i['entityType']),
        null,
      ),
    _ => ('', null),
  };
  // No chip from the wire name. `DbQuery`, `DbSchema`, `DbProfile` are identifiers, and the chip
  // is a label: in an Arabic card it was an English Rust type name inside an RTL frame. The row
  // keeps its kind ("Database") and its summary (the SQL, the scope, the entity type), which is
  // what the reader uses. What the call did, in one word - Query, Schema, Profile - would be
  // better copy and is seven words in two catalogs, so it is the owner's to give; until then the
  // chip is empty rather than wrong.
  return _base(
    r,
    c,
    kind: c.l10n.t('database'),
    icon: Icons.storage,
    primary: primary,
    secondary: secondary,
    forceLtr: true,
  );
}

/// GoalRead (goal_read.rs): the session goal, or `{"goal": null}` when unset.
ToolCardSpec buildGoal(ToolCallRow r, ToolContext c) {
  final parsed = _tryJson(r.outputText ?? '');
  final g = parsed is Map ? parsed['goal'] : null;
  var primary = c.l10n.t('noGoal');
  String? body;
  if (g is Map) {
    primary = _text(g['title']) ??
        _text(g['objective']) ??
        _text(g['text']) ??
        _text(g['goal']) ??
        c.l10n.t('goal');
    body = _text(g['objective']) ??
        _text(g['text']) ??
        const JsonEncoder.withIndent('  ').convert(g);
  } else if (g is String && g.trim().isNotEmpty) {
    primary = _clip(g, 120);
    body = g;
  }
  return _base(
    r,
    c,
    kind: c.l10n.t('goal'),
    icon: Icons.flag_outlined,
    primary: _clip(primary, 120),
    body: body == null ? BodyKind.none : BodyKind.text,
    bodyText: body,
    forceLtr: false,
  );
}

/// MemoryWrite is not registered in the engine yet; the card is here so the day
/// it is wired it does not render raw.
ToolCardSpec buildMemoryWrite(ToolCallRow r, ToolContext c) {
  final i = effectiveInput(r);
  var primary = '';
  for (final k in ['title', 'key', 'content', 'text', 'value']) {
    final v = _s(i[k]);
    if (v.isNotEmpty) {
      primary = v;
      break;
    }
  }
  return _base(
    r,
    c,
    kind: c.l10n.t('memory'),
    icon: Icons.memory,
    primary: _clip(primary, 120),
    forceLtr: false,
  );
}

/// Safety net: every unrecognised tool. The row still has to say what the tool
/// is and what it answered, so a name we have not mapped yet degrades to this
/// generic card (name + one-line result) instead of the raw call payload.
ToolCardSpec buildFallback(ToolCallRow r, ToolContext c) {
  final out = (r.outputText ?? '').trim();
  return _base(
    r,
    c,
    kind: c.l10n.t('tool'),
    icon: Icons.build_outlined,
    primary: r.toolName,
    secondary: r.status == ToolRowStatus.error
        ? null
        : out.isEmpty
            ? statusLabel(cardStatusOf(r.status), c.l10n)
            : _oneLine(out, 120),
    body: BodyKind.keyValue,
    data: effectiveInput(r).entries.map((e) => [e.key, _s(e.value)]).toList(),
  );
}

SpecBuilder builderFor(ToolFamily f) => switch (f) {
      ToolFamily.fileRead => buildRead,
      ToolFamily.fileWrite => buildEdit,
      ToolFamily.shell => buildExecute,
      ToolFamily.search => buildSearch,
      ToolFamily.webFetch => buildWebFetch,
      ToolFamily.todo => buildTodo,
      ToolFamily.message => buildMessage,
      ToolFamily.taskControl => buildTaskControl,
      ToolFamily.agent => buildAgent,
      ToolFamily.skill => buildSkill,
      ToolFamily.workflow => buildWorkflow,
      ToolFamily.nodeRepl => buildRepl,
      ToolFamily.planGuidance => buildPlan,
      ToolFamily.switchMode => buildPlan,
      ToolFamily.mcp => buildMcp,
      ToolFamily.cua => buildCua,
      ToolFamily.submitResult => buildSubmitResult,
      ToolFamily.workflowQuestion => buildWorkflowQuestion,
      ToolFamily.escalate => buildEscalate,
      ToolFamily.automation => buildAutomation,
      ToolFamily.ask => buildAsk,
      ToolFamily.workflowRuns => buildWorkflowRuns,
      ToolFamily.offPeak => buildOffPeak,
      ToolFamily.codeSearch => buildCodeSearch,
      ToolFamily.repoMap => buildRepoMap,
      ToolFamily.sessionSearch => buildSessionSearch,
      ToolFamily.sessionContext => buildSessionContext,
      ToolFamily.recall => buildRecall,
      ToolFamily.doctor => buildDoctor,
      ToolFamily.harness => buildHarness,
      ToolFamily.providers => buildProviders,
      ToolFamily.browser => buildBrowser,
      ToolFamily.db => buildDb,
      ToolFamily.goal => buildGoal,
      ToolFamily.memoryWrite => buildMemoryWrite,
      ToolFamily.unknown => buildFallback,
    };
