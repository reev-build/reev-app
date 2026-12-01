import 'package:reev_state/reev_state.dart';

/// Composer-relevant projection of a conversation snapshot
/// (`control.canStop`, `inputRouting.mode`, `queue.items`).
class ComposerSessionView {
  const ComposerSessionView({
    this.hasSnapshot = false,
    this.canStop = false,
    this.routingMode = 'startNow',
    this.queueItemIds = const [],
  });
  final bool hasSnapshot;
  final bool canStop;

  /// startNow | enqueue | guide | reject | choice
  final String routingMode;
  final List<String> queueItemIds;

  factory ComposerSessionView.from(ConversationSnapshot? s) {
    if (s == null) return const ComposerSessionView();
    final control = s.rest['control'];
    final routing = s.rest['inputRouting'];
    return ComposerSessionView(
      hasSnapshot: true,
      canStop: control is Map && control['canStop'] == true,
      routingMode: routing is Map && routing['mode'] is String ? routing['mode'] as String : 'startNow',
      queueItemIds: [for (final i in s.queueItems) if (i['queueItemId'] is String) i['queueItemId'] as String],
    );
  }

  /// Original: `draftMode || (snapshot !== null && mode !== "reject")`.
  bool routingAllowsSend({required bool draftMode}) =>
      draftMode || (hasSnapshot && routingMode != 'reject');
}
