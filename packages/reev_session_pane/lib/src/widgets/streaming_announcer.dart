// Phase-based screen reader announcements for streaming agent output.
// Rule: never put streaming text in a live region. Announce phases only.
import 'package:flutter/widgets.dart';
import 'package:flutter/semantics.dart';

enum StreamPhase { idle, started, finished, failed, stopped }

class StreamingAnnouncer {
  StreamingAnnouncer({this.minGap = const Duration(seconds: 4)});
  final Duration minGap;
  StreamPhase _last = StreamPhase.idle;
  DateTime? _lastAt;

  /// Call on each phase change. [labels] are localized (Arabic default).
  /// started: "Agent is responding" (polite, once per turn)
  /// finished: "Response complete" (+ optional short summary, e.g. first 80 chars)
  /// failed: assertive. Tool-card state changes go through here too, rate limited.
  void phase(BuildContext context, StreamPhase p,
      {required Map<StreamPhase, String> labels}) {
    if (p == _last || p == StreamPhase.idle) return;
    final now = DateTime.now();
    final urgent = p == StreamPhase.failed;
    if (!urgent &&
        _lastAt != null &&
        now.difference(_lastAt!) < minGap &&
        p != StreamPhase.finished) return;
    _last = urgent ? StreamPhase.idle : p;
    _lastAt = now;
    final msg = labels[p];
    if (msg == null) return;
    SemanticsService.sendAnnouncement(
      View.of(context),
      msg,
      Directionality.of(context),
      assertiveness: urgent ? Assertiveness.assertive : Assertiveness.polite,
    );
  }

  void reset() {
    _last = StreamPhase.idle;
    _lastAt = null;
  }
}
// The streaming bubble itself: Semantics(liveRegion: false, value: <final text only when finished>);
// while streaming expose label "Agent is responding" and hide partial text (ExcludeSemantics around the
// token-updating Text, or Semantics(container:true, label: stableLabel)). After finish, expose full text so
// users can navigate it by swipe/heading. Keep focus on the composer; do not move focus on new rows.
