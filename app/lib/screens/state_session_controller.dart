import 'package:flutter/foundation.dart';
import 'package:reev_session_pane/reev_session_pane.dart' as pane;
import 'package:reev_state/reev_state.dart' as rs;

import '../shell/access_mode.dart';

/// Adapts a reev_state conversation to the session pane's controller.
///
/// The pane gets a light row skeleton (ids, kinds, text for user and assistant
/// rows, so its grouping and header logic work). The real rendering of every
/// row goes through [rawRow] + reev_timeline_rows in the pane's rowBuilder,
/// and the composer through reev_composer in composerBuilder. So this class
/// only owns state mapping and the few commands the pane itself triggers.
class StateSessionController implements pane.SessionPaneController {
  StateSessionController({
    required this.sessionId,
    required this.loadOlderFn,
    required this.stopFn,
    this.resolveFn,
    this.resolveUserInputFn,
    this.queueCommandFn,
    this.hookCommandFn,
    this.modeCommandFn,
    this.hookGateEnabled = false,
  });
  final String sessionId;
  final Future<void> Function() loadOlderFn;
  final Future<void> Function() stopFn;

  /// Sends a queue command (deleteQueueItem / sendQueuedNow) with the current
  /// snapshot revision as CAS base. Null when the transport is not the WS one.
  final Future<void> Function(String type, String queueItemId, int? baseRevision)?
      queueCommandFn;

  /// Sends a workspace-hook command (requestWorkspaceHookReview). No CAS
  /// baseRevision (not in commandsRequiringBaseRevision). Null when the
  /// transport is not the WS one.
  final Future<void> Function(String type, Map<String, dynamic> payload)?
      hookCommandFn;

  /// Sends switchCollaborationMode (CAS: baseRevision). Payload {mode: id}.
  final Future<void> Function(String modeId, int? baseRevision)?
      modeCommandFn;

  /// User ruling 7:34: no hook review gate by default; the v35 banner stays
  /// dormant unless the host enables it.
  final bool hookGateEnabled;
  pane.ApprovalMode _mode = pane.ApprovalMode.normal;
  int? _revision;

  /// Original semantics: dismiss is renderer-local, keyed
  /// `sessionId:bundleDigest`, never persisted. A new digest re-shows it.
  final Set<String> _dismissedHookBundles = {};
  pane.SessionHookAdmission? _hookAdmission;

  pane.SessionHookAdmission? _mapHookAdmission(rs.ConversationSnapshot? snap) {
    if (!hookGateEnabled) return null;
    final a = snap?.rest['workspaceHookAdmission'];
    if (a is! Map) return null;
    final count = a['pendingCount'];
    final digest = a['bundleDigest'];
    if (count is! int || count <= 0 || digest is! String) return null;
    if (_dismissedHookBundles.contains('$sessionId:$digest')) return null;
    final wi = a['workspaceIdentity'];
    return pane.SessionHookAdmission(
        pendingCount: count,
        bundleDigest: digest,
        workspaceIdentity: wi is String ? wi : null);
  }

  @override
  Future<void> reviewWorkspaceHooks() async {
    final a = _hookAdmission;
    final f = hookCommandFn;
    if (a == null || f == null) return;
    await f('requestWorkspaceHookReview', {
      'sessionId': sessionId,
      'bundleDigest': a.bundleDigest,
      if (a.workspaceIdentity != null) 'workspaceIdentity': a.workspaceIdentity,
    });
  }

  @override
  Future<void> dismissWorkspaceHooks() async {
    final a = _hookAdmission;
    if (a == null) return;
    _dismissedHookBundles.add('$sessionId:${a.bundleDigest}');
    _hookAdmission = null;
    final s = _state.value;
    _state.value = pane.SessionPaneState(
        title: s.title,
        rows: s.rows,
        tasks: s.tasks,
        capabilities: s.capabilities,
        mode: s.mode,
        banners: s.banners,
        connecting: s.connecting,
        hasOlder: s.hasOlder,
        modelLabel: s.modelLabel,
        contextUsage: s.contextUsage,
        permission: s.permission);
  }

  /// Resolves a permission through ReevInteractionCommands. Null when the
  /// transport is not the WS one (tests, fixtures).
  final Future<void> Function(rs.PendingInteraction i, String optionId, String? freeText)? resolveFn;
  /// Resolves a userInput through ReevInteractionCommands.resolveUserInput.
  final Future<void> Function(rs.PendingInteraction i, String action,
      {Map<String, dynamic>? content, String? optionId, String? freeText})? resolveUserInputFn;
  final Map<String, rs.PendingInteraction> _interactions = {};

  /// First pending userInput interaction (AskUserQuestion / elicitation).
  /// Replaces the composer; never stored in a draft.
  rs.PendingInteraction? userInput;

  String _headerTitle = 'Reev';
  String get headerTitle => _headerTitle;
  set headerTitle(String v) {
    if (v == _headerTitle) return;
    _headerTitle = v;
    final s = _state.value;
    _state.value = pane.SessionPaneState(
        title: v,
        rows: s.rows,
        tasks: s.tasks,
        capabilities: s.capabilities,
        mode: s.mode,
        banners: s.banners,
        connecting: s.connecting,
        hasOlder: s.hasOlder,
        modelLabel: s.modelLabel,
        contextUsage: s.contextUsage,
        permission: s.permission,
        hookAdmission: s.hookAdmission,
        question: s.question);
  }
  final _state = ValueNotifier<pane.SessionPaneState>(
      const pane.SessionPaneState(connecting: true));
  final Map<String, rs.Row> _raw = {};

  @override
  ValueListenable<pane.SessionPaneState> get state => _state;

  /// The original wire row behind a pane row id.
  rs.Row? rawRow(String id) => _raw[id];

  /// Called on every conversation state change.
  void update(rs.ConversationState st) {
    final snap = st.snapshot;
    _revision = snap?.revision ?? _revision;
    _hookAdmission = _mapHookAdmission(snap);
    final rows = snap?.rows.window ?? const <rs.Row>[];
    _raw
      ..clear()
      ..addEntries(rows.map((r) => MapEntry('${r['rowId']}', r)));
    final control = snap?.rest['control'];
    final canStop = control is Map && control['canStop'] == true;
    _state.value = pane.SessionPaneState(
      title: _headerTitle,
      connecting: st.status == rs.ConversationStatus.connecting && snap == null,
      hasOlder: snap != null && snap.rows.totalCount > rows.length,
      capabilities: pane.SessionCapabilities(
        runtimeReady: st.status != rs.ConversationStatus.closed,
        canStop: canStop,
      ),
      mode: _mode,
      rows: [
        for (final r in rows) skeleton(r),
        // Queued (not yet sent) user messages render as cards after the
        // timeline rows, like the original bottom-dock queue panel.
        for (final q in snap?.queueItems ?? const <Map<String, dynamic>>[])
          pane.QueuedInputRow('queue:${q['queueItemId']}',
              text: '${q['text'] ?? ''}'),
      ],
      permission: permissionPrompt(snap?.pendingInteractions ?? const []),
      question: questionPrompt(),
      hookAdmission: _hookAdmission,
    );
  }

  /// First pending `permission` interaction as the pane's dock prompt.
  /// userInput interactions are mapped by [questionPrompt]; workspaceHookReview
  /// interactions are not mapped yet.
  pane.PermissionPrompt? permissionPrompt(List<Map<String, dynamic>> pending) {
    _interactions.clear();
    userInput = null;
    pane.PermissionPrompt? first;
    for (final i in pending.parseInteractions()) {
      if (i.kind == rs.InteractionKind.userInput) userInput ??= i;
      if (i.kind != rs.InteractionKind.permission) continue;
      _interactions[i.interactionId] = i;
      if (first != null) continue;
      final opts = <pane.PermissionOption>[
        for (final o in i.permissionOptions)
          pane.PermissionOption(o.optionId, o.label, freeText: o.kind == 'custom' && i.allowsFreeText),
      ];
      final full = i.fullAccessOption;
      if (full != null && !opts.any((o) => o.id == full.optionId)) {
        opts.add(pane.PermissionOption(full.optionId, full.label));
      }
      if (opts.isEmpty) continue;
      final d = i.detail;
      first = pane.PermissionPrompt(i.interactionId,
          subject: i.summary ?? i.toolName ?? '',
          detail: d is String ? d : null,
          options: opts);
    }
    return first;
  }

  /// First pending userInput interaction (AskUserQuestion / elicitation) as
  /// the pane's question dock.
  pane.QuestionPrompt? questionPrompt() {
    final i = userInput;
    if (i == null) return null;
    _interactions[i.interactionId] = i;
    final qs = i.questions;
    if (qs.isEmpty) {
      // Plain elicitation: one free-text item.
      return pane.QuestionPrompt(i.interactionId, items: [
        pane.QuestionItem('q0', i.prompt ?? '', options: const []),
      ]);
    }
    return pane.QuestionPrompt(i.interactionId, items: [
      for (var n = 0; n < qs.length; n++)
        pane.QuestionItem('q$n', qs[n].question,
            header: qs[n].header.isEmpty ? null : qs[n].header,
            multiSelect: qs[n].multiSelect,
            options: [
              for (final o in qs[n].options)
                pane.QuestionOption(o.value, o.label, description: o.description),
            ]),
    ]);
  }

  static pane.ConversationRow skeleton(rs.Row r) {
    final id = '${r['rowId']}';
    final text = '${r['text'] ?? ''}';
    switch (r['kind']) {
      case 'turnHeader':
        return pane.TurnHeaderRow(id, turnIndex: 0);
      case 'userInput':
        return pane.UserInputRow(id, text: text);
      case 'assistantText':
        return pane.AssistantTextRow(id,
            markdown: text, streaming: r['state'] == 'streaming');
      case 'reasoning':
        return pane.ReasoningRow(id, text: text);
      case 'toolCall':
        return pane.ToolCallRow(id, toolName: '${r['toolName'] ?? r['name'] ?? ''}');
      default:
        return pane.UnknownRow(id, '${r['kind']}');
    }
  }

  // The pane's own composer is replaced by reev_composer, so these are only
  // reached by pane-internal actions.
  @override
  Future<void> sendText(String text, List<pane.ComposerChip> chips) async {}
  @override
  Future<void> stop() => stopFn();
  /// Original wire ids (GLM set): normal maps to the server's 'default'.
  static String modeId(pane.ApprovalMode m) => accessModeId(m);

  @override
  Future<void> setMode(pane.ApprovalMode mode) async {
    // Optimistic: the snapshot's config confirms asynchronously.
    _mode = mode;
    final s = _state.value;
    _state.value = pane.SessionPaneState(
        title: s.title,
        rows: s.rows,
        tasks: s.tasks,
        capabilities: s.capabilities,
        mode: mode,
        banners: s.banners,
        connecting: s.connecting,
        hasOlder: s.hasOlder,
        modelLabel: s.modelLabel,
        contextUsage: s.contextUsage,
        permission: s.permission,
        hookAdmission: s.hookAdmission,
        question: s.question);
    final f = modeCommandFn;
    if (f == null) return;
    await f(modeId(mode), _revision);
  }
  @override
  Future<void> loadOlder() => loadOlderFn();
  @override
  Future<void> answerPermission(String promptId, String optionId, {String? text}) async {
    final f = resolveFn;
    final i = _interactions[promptId];
    if (f == null || i == null) return;
    await f(i, optionId, (text != null && text.isNotEmpty) ? text : null);
  }

  @override
  Future<void> answerQuestion(String promptId, List<pane.QuestionAnswer> answers) async {
    final f = resolveUserInputFn;
    final i = _interactions[promptId];
    if (f == null || i == null) return;
    if (answers.isEmpty) {
      await f(i, 'decline');
      return;
    }
    // AskUserQuestion content shape: {answers: {question: answer}}. Keyed by
    // question text (the wire format has no question ids); a typed Other
    // answer wins over the selected options.
    final qs = i.questions;
    final content = <String, dynamic>{
      'answers': {
        for (var n = 0; n < answers.length; n++)
          (n < qs.length ? qs[n].question : answers[n].itemId):
              (answers[n].otherText != null && answers[n].otherText!.isNotEmpty)
                  ? answers[n].otherText
                  : answers[n].selected.join(', '),
      },
    };
    await f(i, 'accept', content: content);
  }

  // Queued-message card: cancel removes the item, send-now consumes it.
  @override
  Future<void> cancelQueued(String rowId) =>
      _queueCommand('deleteQueueItem', rowId);
  @override
  Future<void> sendQueued(String rowId) => _queueCommand('sendQueuedNow', rowId);

  Future<void> _queueCommand(String type, String rowId) async {
    final f = queueCommandFn;
    if (f == null || !rowId.startsWith('queue:')) return;
    await f(type, rowId.substring('queue:'.length), _revision);
  }
  @override
  void dismissBanner(String id) {}

  void dispose() => _state.dispose();
}
