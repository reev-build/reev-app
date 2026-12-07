import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_state/reev_state.dart' as rs;

/// One answer a pending request actually offered.
///
/// `optionId` is the request's own id, carried by the `approvalNeeded` event. It is never built here:
/// the host's resolve_interaction looks the id up in that request's own option list and refuses
/// anything it did not offer (`invalid("optionId")`), so an invented allow/deny pair would fail on the
/// phone rather than answer. A request that offers no allow option gets no Allow button.
class ApprovalOption {
  const ApprovalOption({required this.optionId, required this.kind});

  final String optionId;

  /// The engine's kind: allowOnce, allowAlways, deny, fullAccess, or a custom id's own kind.
  final String kind;

  bool get isAllow => kind.toLowerCase().contains('allow') || kind.toLowerCase().contains('approve');
  bool get isDeny => kind.toLowerCase().contains('deny') || kind.toLowerCase().contains('reject');
  bool get isAlways => kind.toLowerCase().contains('always');
}

/// A request waiting for an answer, as the notifications channel announced it.
class PendingApproval {
  const PendingApproval({
    required this.sessionId,
    required this.interactionId,
    this.toolName,
    this.title,
    this.options = const [],
  });

  final String sessionId, interactionId;
  final String? toolName, title;
  final List<ApprovalOption> options;

  /// The plain allow answer, or an always-allow when that is the only allow on offer. Null when the
  /// request offered none: there is then no Allow button, because there is no id to send.
  ApprovalOption? get allow {
    for (final o in options) {
      if (o.isAllow && !o.isAlways) return o;
    }
    for (final o in options) {
      if (o.isAllow) return o;
    }
    return null;
  }

  /// The plain deny answer. Null when the request offered none.
  ApprovalOption? get deny {
    for (final o in options) {
      if (o.isDeny && !o.isAlways) return o;
    }
    for (final o in options) {
      if (o.isDeny) return o;
    }
    return null;
  }
}

/// Approvals the notifications channel has announced and nothing has resolved yet.
///
/// Keyed by interaction id, not by workspace: the channel reports a sessionId and the host answers by
/// interaction id, so a workspace key would be a second opinion nothing checks. An entry leaves on the
/// host's own `approvalResolved` - or when the answer's ack says it landed - and stays put when the
/// answer is refused, because a row that vanishes on a refused answer tells the person it worked.
class PendingApprovalsNotifier extends Notifier<List<PendingApproval>> {
  @override
  List<PendingApproval> build() => const [];

  void upsert(PendingApproval a) {
    final next = [for (final x in state) if (x.interactionId != a.interactionId) x, a];
    state = List.unmodifiable(next);
  }

  void remove(String interactionId) {
    if (!state.any((x) => x.interactionId == interactionId)) return;
    state = List.unmodifiable([
      for (final x in state)
        if (x.interactionId != interactionId) x
    ]);
  }

  void clear() => state = const [];
}

final pendingApprovalsProvider =
    NotifierProvider<PendingApprovalsNotifier, List<PendingApproval>>(
        PendingApprovalsNotifier.new);

/// Answer one pending request with one of the ids it offered.
typedef ApprovalAnswer = Future<rs.CommandAckResult> Function(
    String sessionId, String interactionId, String optionId);

/// The answer route, or null when this transport cannot send commands.
///
/// `resolveInteraction` is a command, not a CAS write: the request id and the option id travel in the
/// payload, and the host looks the option up in that request's own list. The ids are passed through as
/// they arrived - nothing here chooses or builds one.
final approvalAnswerProvider = Provider<ApprovalAnswer?>((ref) {
  final t = ref.watch(rs.conversationTransportProvider);
  if (t is! rs.CommandTransport) return null;
  final cmd = t as rs.CommandTransport;
  return (sessionId, interactionId, optionId) => cmd.sendCommand(
        type: 'resolveInteraction',
        sessionId: sessionId,
        payload: {
          'interactionId': interactionId,
          'answer': {'optionId': optionId},
        },
        commandId: rs.newCommandId(),
      );
});
