// Port of the pure part of use-typewriter.ts: the draft's PEN.
//
// The model's script arrives in chunks and the scanner sees jumps: a whole
// `phase("implement")` in one delta, sometimes two phases at once. The pen
// turns jumps back into writing: one station at a time, one character every
// PEN_MS, a PEN_GAP_MS pause after a station before the next is revealed; a
// station the pen has not reached is not on the track yet, even if the
// scanner knows it. A name that grows mid-write (the unclosed `phase("ver`
// got more characters) the pen keeps writing; a name that shrinks or changes
// prefix (should not happen, but stay safe under streaming) retreats to the
// common prefix.
//
// Timing keys on CONTENT only: a fresh array per chunk never interrupts a
// pen mid-stroke. Under reduced motion a whole station counts as written at
// once (stations are still revealed one by one, just not letter by letter).
//
// The React #185 revision (the empty-spin that took the chat area down): the
// pen only reveals when there IS a station to reveal. "Reveal immediately
// while there are no stations yet" made an empty draft reveal a station that
// does not exist, get clipped back to 0, reveal again... an endless setState
// in the effect. The spin only burned CPU, but it kept an update forever
// pending; once projection frames piled up into dozens of synchronous
// commits, the nested-update counter passed 50 and the error boundary took
// over.

const int penMs = 24;
const int penGapMs = 120;

/// The pen's position: [visible] stations revealed (later stations are not on
/// the track yet) and, per revealed station, the characters written out.
class PenState {
  const PenState({required this.visible, required this.shown});
  final int visible;
  final List<int> shown;

  /// The pen caught up with the stream (nothing to write, nothing to
  /// reveal): the caret blinks.
  bool idle(List<String> names, bool reducedMotion) {
    final at = visible - 1;
    if (at < 0 || visible != names.length) return false;
    final shownAt = reducedMotion ? names[at].length : shown[at];
    return shownAt >= names[at].length;
  }
}

/// What the timer driver needs to know after a content change or a tick.
enum PenStep {
  /// The pen was reconciled backwards (names changed); apply and re-ask.
  reconciled,

  /// Write the next character of the current station after [penMs].
  write,

  /// Reveal the next station after [penGapMs].
  reveal,

  /// Reveal the next station immediately (there is no current station yet).
  revealNow,

  /// Nothing to do (caught up, or not a draft).
  settled,
}

int _commonPrefix(String a, String b) {
  var i = 0;
  while (i < a.length && i < b.length && a.codeUnitAt(i) == b.codeUnitAt(i)) {
    i++;
  }
  return i;
}

/// Station names changed (shorter / different prefix / fewer stations): pull
/// the pen back to where it still holds. Unchanged: the same state.
PenState penReconcile(
    PenState state, List<String> names, List<String> previous) {
  final visible = state.visible < names.length ? state.visible : names.length;
  var changed = visible != state.visible;
  final shown = <int>[];
  for (var i = 0; i < visible; i++) {
    final count = i < state.shown.length ? state.shown[i] : 0;
    final next =
        _commonPrefix(i < previous.length ? previous[i] : '', names[i]);
    final clamped = count < next ? count : next;
    if (clamped != count) changed = true;
    shown.add(clamped);
  }
  return changed ? PenState(visible: visible, shown: shown) : state;
}

/// Per-station written counts as rendered: under reduced motion a whole
/// revealed station counts as written.
List<int> penShownOf(PenState state, List<String> names, bool reducedMotion) =>
    reducedMotion
        ? [
            for (var i = 0; i < state.shown.length; i++)
              i < names.length ? names[i].length : 0
          ]
        : state.shown;

/// The pen's next move. [names] is the scanner's current station-name
/// sequence, [previous] the names the pen last saw.
({PenStep step, PenState state}) penNext(
  PenState state,
  List<String> names,
  List<String> previous,
  bool reducedMotion,
) {
  final pen = penReconcile(state, names, previous);
  if (!identical(pen, state)) return (step: PenStep.reconciled, state: pen);
  final at = pen.visible - 1;
  final target = at >= 0 ? names[at] : null;
  final written =
      target == null ? 0 : penShownOf(pen, names, reducedMotion)[at];
  if (target != null && written < target.length) {
    // Write the current station letter by letter (under reduced motion
    // `written` is already the whole station and never lands here).
    return (step: PenStep.write, state: pen);
  }
  // The current station is done (or there is none yet): reveal only when a
  // next station EXISTS; an empty draft does nothing.
  if (names.length <= pen.visible) return (step: PenStep.settled, state: pen);
  return (
    step: target == null ? PenStep.revealNow : PenStep.reveal,
    state: pen
  );
}

/// One tick of the driver: write one more character of the current station.
PenState penWriteTick(PenState pen) {
  final shown = List<int>.of(pen.shown);
  shown[pen.visible - 1] = shown[pen.visible - 1] + 1;
  return PenState(visible: pen.visible, shown: shown);
}

/// One tick of the driver: reveal the next station with 0 characters written.
PenState penRevealTick(PenState pen) =>
    PenState(visible: pen.visible + 1, shown: [...pen.shown, 0]);
