import 'highspeed_card_api.dart';

/// How a session's highspeed card stands right now.
///
/// The three non-idle cases are deliberately distinct rather than folded into a null:
/// "nothing has been drawn", "a draw is in flight" and "the card that was live has
/// expired" are three different things for the composer to say, and a surface that has
/// to infer them from nulls gets at least one of them wrong.
enum HighspeedCardPhase { none, drawing, active, expired }

/// What a send got back from `prepareTurn`, in the shape the send needs: whether to run
/// accelerated, and the execution to carry if so.
class HighspeedPrepareOutcome {
  const HighspeedPrepareOutcome({
    required this.accelerated,
    this.execution,
    this.card,
    this.reason,
    this.nextDrawAt,
  });

  final bool accelerated;

  /// `modelSelection` + `modelExecution` as the send carries them, or null when the turn
  /// runs on the session's own model.
  final Map<String, Object?>? execution;
  final HighspeedCard? card;

  /// Why the turn was not accelerated: cooldown, unavailable, foreign-card, draw-miss,
  /// draw-timeout, no-coding-plan, automation.
  final String? reason;
  final DateTime? nextDrawAt;
}

/// Session-scoped state for the highspeed card: one card, one clock, one place for the
/// send budget.
///
/// It owns the three calls that make a card real - `getSnapshot` on load, `prepareTurn`
/// on send, `invalidateCard` on expiry - and nothing else. The surface reads this state
/// and draws it; it never calls the service itself, so a card can only be shown if this
/// state holds one.
class HighspeedCardController {
  HighspeedCardController({
    required HighspeedCardApi api,
    DateTime Function()? clock,
  })  : _api = api,
        _clock = clock ?? DateTime.now;

  final HighspeedCardApi _api;
  final DateTime Function() _clock;
  final List<void Function()> _listeners = [];

  /// The one number a send waits for a draw. The reference waits inside its send
  /// (HIGHSPEED_SEND_WAIT_BUDGET_MS); ours is the same idea and lives here so no call
  /// site invents its own.
  /// 1000, from the copy: HIGHSPEED_SEND_WAIT_BUDGET_MS
  /// (highspeedSend.ts:104 @ REEV archive 2026-12-01, copy c7735821, 26,141
  /// files). The copy stages a second, decorative read after the draw
  /// (HIGHSPEED_REGULAR_TPS_WAIT_BUDGET_MS, :109, spent from the remainder); we
  /// do not, because it only computes the savings figure and nothing here draws
  /// it - so this is the whole wait, and our send can never be slower than the
  /// copy's.
  static const int sendWaitBudgetMs = 1000;

  HighspeedCard? _card;
  bool _drawing = false;
  String? _expiredCardId;
  bool _invalidated = false;

  HighspeedCard? get card => _card;
  bool get drawing => _drawing;

  /// The card that expired, once its invalidation has been asked for. Null when nothing
  /// expired, which is what keeps `expired` from meaning "no card".
  String? get expiredCardId => _expiredCardId;

  HighspeedCardPhase get phase {
    if (_drawing) return HighspeedCardPhase.drawing;
    final c = _card;
    if (c != null && !c.isExpiredAt(_clock())) return HighspeedCardPhase.active;
    if (_expiredCardId != null) return HighspeedCardPhase.expired;
    return HighspeedCardPhase.none;
  }

  /// Time left on the live card, never negative. Zero when there is no card.
  Duration get remaining => _card?.remainingAt(_clock()) ?? Duration.zero;

  void addListener(void Function() l) => _listeners.add(l);
  void removeListener(void Function() l) => _listeners.remove(l);
  void _notify() {
    for (final l in List.of(_listeners)) {
      l();
    }
  }

  /// `getSnapshot` on session load. A card the host still holds is adopted; one that is
  /// already past its expiry is recorded as expired rather than shown.
  Future<void> load() async {
    final snap = await _api.snapshot();
    _drawing = snap.drawing;
    final c = snap.card;
    if (c != null && c.isExpiredAt(_clock())) {
      _card = null;
      _expiredCardId = c.cardId;
    } else {
      _card = c;
      if (c != null) _expiredCardId = null;
    }
    _invalidated = false;
    _notify();
  }

  /// `prepareTurn` on send, with the selection the user actually submitted: the card
  /// takes that provider and model, so the caller has to pass the submit selection and
  /// not just the session id.
  Future<HighspeedPrepareOutcome> prepareForSend({
    required String taskId,
    required String providerId,
    required String model,
    String? reasoningLevel,
    String? automationId,
  }) async {
    _drawing = true;
    _notify();
    try {
      final r = await _api.prepareTurn(
        taskId: taskId,
        providerId: providerId,
        model: model,
        reasoningLevel: reasoningLevel,
        waitBudgetMs: sendWaitBudgetMs,
        automationId: automationId,
      );
      _drawing = false;
      if (r.accelerated) {
        _card = r.card;
        _expiredCardId = null;
        _invalidated = false;
        _notify();
        // Split exactly as the reference does (buildHighspeedRuntimeOverride): the
        // selection the card runs on, plus the execution that carries its credentials
        // and the rules that let the same turn continue on the session's own model.
        final ex = r.execution ?? const <String, Object?>{};
        return HighspeedPrepareOutcome(
          accelerated: true,
          card: r.card,
          nextDrawAt: r.nextDrawAt,
          execution: {
            'modelSelection': ex['modelSelection'],
            'modelExecution': <String, Object?>{
              'selectionScope': 'execution',
              if (ex['requestAuth'] != null) 'requestAuth': ex['requestAuth'],
              if (ex['selectionFallback'] != null)
                'selectionFallback': ex['selectionFallback'],
            },
          },
        );
      }
      // A fallback leaves whatever card the host holds alone: it is not this turn's to
      // show, and a foreign card is the host's business, not the composer's.
      _notify();
      return HighspeedPrepareOutcome(
        accelerated: false,
        reason: r.reason,
        nextDrawAt: r.nextDrawAt,
      );
    } catch (_) {
      _drawing = false;
      _notify();
      rethrow;
    }
  }

  /// Called by the surface's ticker. Once the card is past its expiry it is dropped and
  /// the host is told, once, so the phase becomes `expired` and never silently `none`.
  Future<void> tick() async {
    final c = _card;
    if (c == null || _invalidated) return;
    if (!c.isExpiredAt(_clock())) return;
    _invalidated = true;
    _card = null;
    _expiredCardId = c.cardId;
    _notify();
    await _api.invalidateCard(c.cardId);
  }
}
