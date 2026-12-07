// Port of the pure part of useFreshFills (WorkflowTimelineFills.tsx): which
// fills are "fresh" right now: within two seconds of their `filledAt`. The
// model has no time; the clock lives only here, only for these two seconds.
// Fills with a head and phase-less fills (the pen mark) count the same.

/// How long a fill redraws its frame and colours its head warning after
/// joining the run.
const int fillFreshMs = 2000;

/// The fresh set at [nowMs] (milliseconds epoch, like Date.now).
Set<String> freshFillsAt(
        List<({String holeId, int? filledAt})> fills, int nowMs) =>
    {
      for (final fill in fills)
        if (fill.filledAt != null && nowMs - fill.filledAt! < fillFreshMs)
          fill.holeId,
    };

/// When the fresh set empties itself (the latest fresh fill's expiry),
/// relative to [nowMs]; null when nothing is fresh. The widget arms one
/// timer for this instead of reading the clock per frame.
int? freshFillsExpireInMs(
    List<({String holeId, int? filledAt})> fills, int nowMs) {
  final fresh = freshFillsAt(fills, nowMs);
  if (fresh.isEmpty) return null;
  int? latest;
  for (final fill in fills) {
    if (fresh.contains(fill.holeId)) {
      final at = fill.filledAt ?? nowMs;
      if (latest == null || at > latest) latest = at;
    }
  }
  final left = latest! + fillFreshMs - nowMs;
  return left < 0 ? 0 : left;
}
