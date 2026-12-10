import 'ws_conversation_transport.dart';

/// Typed view of a snapshot `pendingInteractions` item (TS snapshot.ts). Unknown keys stay in [raw].
enum InteractionKind { permission, userInput, workspaceHookReview }

class PermissionOption {
  const PermissionOption(this.optionId, this.label, this.kind, this.response);
  final String optionId;
  final String label;
  final String kind; // allowOnce | allowAlways | deny | custom
  final Map<String, dynamic>? response;
  bool get isDeny => kind == 'deny';
}

class ElicitationQuestion {
  const ElicitationQuestion(this.question, this.header, this.options, this.multiSelect);
  final String question;
  final String header;
  final List<({String value, String label, String? description})> options;
  final bool multiSelect;
}

class PendingInteraction {
  PendingInteraction._(this.raw, this.interactionId, this.kind, this.anchorRowId, this.createdAt, this.payload);

  /// Returns null for a malformed item or an unknown kind (callers skip it).
  static PendingInteraction? tryParse(Map<String, dynamic> j) {
    final id = j['interactionId'];
    final payload = j['payload'];
    if (id is! String || id.isEmpty || payload is! Map) return null;
    final kind = switch (j['kind']) {
      'permission' => InteractionKind.permission,
      'userInput' => InteractionKind.userInput,
      'workspaceHookReview' => InteractionKind.workspaceHookReview,
      _ => null,
    };
    if (kind == null || payload['kind'] != j['kind']) return null; // outer kind must equal payload.kind
    return PendingInteraction._(j, id, kind, (j['anchorRowId'] as num?)?.toInt(), (j['createdAt'] as num?)?.toInt() ?? 0,
        payload.cast<String, dynamic>());
  }

  final Map<String, dynamic> raw;
  final String interactionId;
  final InteractionKind kind;
  final int? anchorRowId;
  final int createdAt;
  final Map<String, dynamic> payload;

  Map<String, dynamic>? get autoResolution => (raw['autoResolution'] as Map?)?.cast<String, dynamic>();
  bool get isSnoozed => autoResolution?['state'] == 'snoozed';
  Map<String, dynamic>? get origin => (raw['origin'] as Map?)?.cast<String, dynamic>();

  // ---- permission ----
  String? get toolName => payload['toolName'] as String?;
  String? get summary => payload['summary'] as String?;
  Object? get detail => payload['detail'];
  bool get allowsFreeText => payload['freeText'] == true;

  /// Engine `riskLevel` ("high" | "medium" | "low"); null when absent.
  String? get riskLevel => (payload['riskLevel'] ?? payload['risk']) as String?;

  /// Engine `reason` ("title: detail"). Used when [summary] is absent.
  String? get reason => payload['reason'] as String?;

  List<PermissionOption> get permissionOptions => [
        for (final o in (payload['options'] as List? ?? const []))
          if (o is Map && o['optionId'] is String)
            PermissionOption(o['optionId'] as String, (o['label'] as String?) ?? o['optionId'] as String,
                (o['kind'] as String?) ?? 'custom', (o['response'] as Map?)?.cast<String, dynamic>())
      ];

  PermissionOption? get fullAccessOption {
    final o = payload['fullAccessOption'];
    if (o is! Map) return null;
    return PermissionOption((o['optionId'] as String?) ?? 'fullAccess', (o['label'] as String?) ?? 'Full access', 'custom',
        (o['response'] as Map?)?.cast<String, dynamic>());
  }

  // ---- userInput (elicitation) ----
  String? get prompt => payload['prompt'] as String?;

  /// Sensitive input must never be drafted or kept in history.
  bool get sensitive => payload['sensitive'] == true;
  bool get isAskUserQuestion => payload['toolName'] == 'AskUserQuestion';

  List<ElicitationQuestion> get questions => [
        for (final q in (payload['questions'] as List? ?? const []))
          if (q is Map)
            ElicitationQuestion(
                (q['question'] as String?) ?? '',
                (q['header'] as String?) ?? '',
                [
                  for (final o in (q['options'] as List? ?? const []))
                    if (o is Map)
                      (
                        // A payload that carries only a label - the shape the AskUserQuestion
                        // adapter produces - used to give every option the same empty value, so a tap
                        // recorded '' and the answer came back as an empty string that looked like a
                        // choice. The label is what the user saw, so it is the value that goes back.
                        value: (o['value'] as String?) ?? (o['label'] as String?) ?? '',
                        label: (o['label'] as String?) ?? '',
                        description: o['description'] as String?
                      )
                ],
                q['multiSelect'] == true)
      ];
}

extension SnapshotInteractions on List<Map<String, dynamic>> {
  /// Parsed pending interactions, malformed or unknown-kind items skipped.
  List<PendingInteraction> parseInteractions() => [
        for (final m in this)
          if (PendingInteraction.tryParse(m) case final p?) p
      ];
}

/// Result of resolving an interaction. First-come-first-served: a late resolve is a `noop` ACK
/// with `proto.alreadyResolved`.
class ResolveOutcome {
  const ResolveOutcome(this.ack);
  final CommandAckResult ack;
  bool get resolved => ack.status == 'accepted';
  bool get alreadyResolved => ack.status == 'noop' && ack.reasonCode == 'proto.alreadyResolved';
  String? get resolvedByOptionId {
    final r = ack.result;
    if (r is Map && r['resolvedBy'] is Map) return (r['resolvedBy'] as Map)['optionId'] as String?;
    return null;
  }
}

/// Result of the badge's tap. The engine answers `{snoozed, state}`
/// (`engine_executor.rs:726-742`), and when nothing was paused it answers with
/// `fault.session.interactionNotSnoozable` while keeping that state in `result`,
/// so the badge can keep drawing what the prompt is actually doing instead of a
/// snooze that did not happen.
class SnoozeOutcome {
  const SnoozeOutcome(this.ack);
  final CommandAckResult ack;

  /// True only when the engine says it paused this question. An admitted ack is
  /// not enough: the refusal is also an ack, and it carries `snoozed: false`.
  bool get snoozed {
    final r = ack.result;
    return r is Map && r['snoozed'] == true;
  }

  /// The engine's own discriminator: `hiddenGrace` | `visibleCountdown` |
  /// `snoozed` (auto_resolution.rs:48-57). Null when the ack carries no state.
  String? get state {
    final r = ack.result;
    if (r is! Map) return null;
    final s = r['state'];
    return s is String ? s : null;
  }

  bool get notSnoozable => ack.reasonCode == 'fault.session.interactionNotSnoozable';

  /// A tap that did not stop anything. The caller must say so: the same shape as
  /// a snooze that worked is what makes a refusal look like it landed.
  bool get refused => !snoozed;
}

class ReevInteractionCommands {
  ReevInteractionCommands(this.transport);
  final ReevWsConversationTransport transport;

  Future<ResolveOutcome> _resolve(String sessionId, String interactionId, Map<String, dynamic> answer, String? commandId) async =>
      ResolveOutcome(await transport.sendCommand(
          type: 'resolveInteraction',
          sessionId: sessionId,
          commandId: commandId,
          payload: {'interactionId': interactionId, 'answer': answer}));

  /// Permission: `optionId` names the chosen option (allowOnce | allowAlways | deny | fullAccess | custom
  /// id from the item). There is no literal "always" decision. [freeText] only when the item allows it.
  /// [content] (optional) rides on an allow answer only, e.g. the workflow confirmation's adjusted settings
  /// {subagent_model, max_concurrency}; null = nothing changed, no key sent.
  Future<ResolveOutcome> resolvePermission(String sessionId, PendingInteraction i, String optionId,
      {String? freeText, Map<String, dynamic>? content, String? commandId}) {
    if (i.kind != InteractionKind.permission) throw ArgumentError('not a permission interaction');
    final known = {...i.permissionOptions.map((o) => o.optionId), if (i.fullAccessOption != null) i.fullAccessOption!.optionId};
    if (!known.contains(optionId)) throw ArgumentError('unknown optionId $optionId');
    if (freeText != null && !i.allowsFreeText) throw ArgumentError('this permission does not accept freeText');
    return _resolve(sessionId, i.interactionId, {'optionId': optionId, if (freeText != null) 'freeText': freeText, if (content != null) 'content': content}, commandId);
  }

  /// The countdown badge's tap: stop this question's auto-answer countdown
  /// (`snoozeInteractionAutoResolution`, command.rs:26, `engine_executor.rs:726`).
  ///
  /// userInput only, by construction: a permission prompt never registers a
  /// countdown (`auto_resolution.rs:302-306`), so the engine would refuse it and
  /// the tap must not be offered there. An already-snoozed prompt is refused the
  /// same way, which is what lets the badge report `canSnooze` false and stop
  /// drawing the ring (`connected_sidebar.dart:639`).
  Future<SnoozeOutcome> snoozeAutoResolution(String sessionId, PendingInteraction i,
      {String? commandId}) {
    if (i.kind != InteractionKind.userInput) throw ArgumentError('not a userInput interaction');
    return snoozeInteractionAutoResolution(sessionId, i.interactionId, commandId: commandId);
  }

  /// The same command by id, for a caller that holds the id the hub reported in
  /// the index summary rather than the snapshot item.
  Future<SnoozeOutcome> snoozeInteractionAutoResolution(String sessionId, String interactionId,
          {String? commandId}) async =>
      SnoozeOutcome(await transport.sendCommand(
          type: 'snoozeInteractionAutoResolution',
          sessionId: sessionId,
          commandId: commandId,
          payload: {'interactionId': interactionId}));

  /// userInput / elicitation: `action` accept|decline|cancel, `content` e.g.
  /// `{answers: {'Q': 'B'}, annotations: {}}` for AskUserQuestion, or a plain [freeText]/[optionId] reply.
  Future<ResolveOutcome> resolveUserInput(String sessionId, PendingInteraction i,
      {String? action, Map<String, dynamic>? content, String? optionId, String? freeText, String? commandId}) {
    if (i.kind != InteractionKind.userInput) throw ArgumentError('not a userInput interaction');
    if (action != null && !const {'accept', 'decline', 'cancel'}.contains(action)) {
      throw ArgumentError('invalid action $action');
    }
    return _resolve(sessionId, i.interactionId, {
      if (optionId != null) 'optionId': optionId,
      if (freeText != null) 'freeText': freeText,
      if (action != null) 'action': action,
      if (content != null) 'content': content,
    }, commandId);
  }
}

/// Typed `turnHeader` row (TS rows.ts). There is NO turn index field.
class TurnHeaderRow {
  const TurnHeaderRow(this.rowId, this.turnId, this.origin, this.state, this.startedAt,
      {this.endedAt, this.activeMs, this.outputTokens, this.executionKind, this.sourceCommandId, this.fileChanges});

  static TurnHeaderRow? tryParse(Map<String, dynamic> r) {
    if (r['kind'] != 'turnHeader' || r['rowId'] is! int || r['turnId'] is! String) return null;
    return TurnHeaderRow(r['rowId'] as int, r['turnId'] as String, (r['origin'] as String?) ?? 'userInput',
        (r['state'] as String?) ?? 'running', (r['startedAt'] as num?)?.toInt() ?? 0,
        endedAt: (r['endedAt'] as num?)?.toInt(),
        activeMs: (r['activeMs'] as num?)?.toInt(),
        outputTokens: (r['outputTokens'] as num?)?.toInt(),
        executionKind: r['executionKind'] as String?,
        sourceCommandId: r['sourceCommandId'] as String?,
        fileChanges: (r['fileChanges'] as Map?)?.cast<String, dynamic>());
  }

  final int rowId;
  final String turnId;
  final String origin; // userInput|backgroundResult|goalContinuation|editRerun|workflowLaunch
  final String state; // running|completedSuccess|completedInterrupted|failed
  final int startedAt;
  final int? endedAt, activeMs, outputTokens;
  final String? executionKind, sourceCommandId;
  final Map<String, dynamic>? fileChanges;

  bool get isRunning => state == 'running';

  /// The UI divider text: `turn · origin · state`.
  String get dividerLabel => 'turn · $origin · $state';
}
