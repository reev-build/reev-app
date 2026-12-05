import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_state/reev_state.dart';

/// Decides whether a conversation's `control.canStop` is stale: a run the
/// hub cannot still own (it started before this process's hub booted). The
/// app overrides this with the same rule the session pane uses to settle an
/// orphaned turn, so the composer's Stop button, its queue hint and its
/// routing agree with the pane instead of showing a running turn that is
/// already settled. Defaults to "never stale".
typedef RunSettledFn = bool Function(ConversationSnapshot? snapshot);

final runSettledProvider = Provider<RunSettledFn>((ref) => (_) => false);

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

  factory ComposerSessionView.from(ConversationSnapshot? s, {bool settled = false}) {
    if (s == null) return const ComposerSessionView();
    final control = s.rest['control'];
    final routing = s.rest['inputRouting'];
    final rawCanStop = control is Map && control['canStop'] == true;
    final rawRouting = routing is Map && routing['mode'] is String ? routing['mode'] as String : 'startNow';
    return ComposerSessionView(
      hasSnapshot: true,
      // A settled run is over: the composer must read idle (send button,
      // normal placeholder) and the next message starts a turn, not a queued
      // follow-up to a turn nobody is running.
      canStop: rawCanStop && !settled,
      routingMode: settled ? 'startNow' : rawRouting,
      queueItemIds: [for (final i in s.queueItems) if (i['queueItemId'] is String) i['queueItemId'] as String],
    );
  }

  /// Original: `draftMode || (snapshot !== null && mode !== "reject")`.
  bool routingAllowsSend({required bool draftMode}) =>
      draftMode || (hasSnapshot && routingMode != 'reject');
}
