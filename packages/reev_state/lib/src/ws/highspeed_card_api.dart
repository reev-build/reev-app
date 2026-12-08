import 'reev_ws_client.dart';

/// Client for the hub's `host/highspeed-card/*` service
/// (`backend/crates/reev-services/src/highspeed.rs`, registered at
/// `backend/crates/reev-protocol/src/services_remote.rs:47` over the Coding Plan
/// gateway, channel `highspeed-card`).
///
/// Wire contract, read from the Rust service rather than guessed:
/// - `host/highspeed-card/prepareTurn`
///   `{taskId, providerId, model, reasoningLevel?, waitBudgetMs?, automationId?}`
///   -> `{kind: "accelerated" | "fallback", reason?, card?, nextDrawAt?, execution?}`
/// - `host/highspeed-card/getSnapshot` -> `{card, nextDrawAt, drawing}`
/// - `host/highspeed-card/invalidateCard` -> bool (the card id is the single
///   positional argument, not an object)
/// - `host/highspeed-card/healthy` -> `{cardId, promptTokens, completionTokens,
///   durationSeconds}` (the card id is the single positional argument)
///
/// The card's `issuedAt` and `expiresAt` are epoch milliseconds, the same unit
/// the service's clock uses.
class HighspeedCard {
  const HighspeedCard({
    required this.cardId,
    required this.taskId,
    required this.provider,
    required this.model,
    required this.issuedAt,
    required this.expiresAt,
  });

  final String cardId;
  final String taskId;
  final String provider;
  final String model;
  final DateTime issuedAt;
  final DateTime expiresAt;

  /// Null when the payload is not a card, so a caller cannot mistake a partial
  /// answer for a live one.
  static HighspeedCard? fromJson(Object? v) {
    if (v is! Map) return null;
    final id = v['cardId'];
    final model = v['model'];
    final expires = v['expiresAt'];
    if (id is! String || id.isEmpty || model is! String || expires is! num) {
      return null;
    }
    final issued = v['issuedAt'];
    return HighspeedCard(
      cardId: id,
      taskId: '${v['taskId'] ?? ''}',
      provider: '${v['provider'] ?? ''}',
      model: model,
      issuedAt: _at(issued),
      expiresAt: _at(expires),
    );
  }

  /// True once the card can no longer be used. The service expires its own copy
  /// on the same boundary, so the client and the host agree without a poll.
  bool isExpiredAt(DateTime now) => !now.isBefore(expiresAt);

  /// Time left on the card, never negative: the toolbar shows zero rather than a
  /// countdown that runs backwards.
  Duration remainingAt(DateTime now) {
    final d = expiresAt.difference(now);
    return d.isNegative ? Duration.zero : d;
  }

  @override
  String toString() => 'HighspeedCard($cardId, $provider/$model, '
      'expires ${expiresAt.toIso8601String()})';
}

DateTime _at(Object? ms) => ms is num
    ? DateTime.fromMillisecondsSinceEpoch(ms.toInt(), isUtc: true)
    : DateTime.fromMillisecondsSinceEpoch(0, isUtc: true);

/// `getSnapshot`: the card the host currently holds, if any, plus what it is
/// doing. `drawing` is true while a draw is in flight, which is the difference
/// between "no card yet" and "a card is being fetched".
class HighspeedSnapshot {
  const HighspeedSnapshot({this.card, this.nextDrawAt, this.drawing = false});

  final HighspeedCard? card;
  final DateTime? nextDrawAt;
  final bool drawing;

  static HighspeedSnapshot fromJson(Object? v) {
    if (v is! Map) return const HighspeedSnapshot();
    final next = v['nextDrawAt'];
    return HighspeedSnapshot(
      card: HighspeedCard.fromJson(v['card']),
      nextDrawAt: next is num
          ? DateTime.fromMillisecondsSinceEpoch(next.toInt(), isUtc: true)
          : null,
      drawing: v['drawing'] == true,
    );
  }
}

/// `prepareTurn`: the answer a send gets. `accelerated` means the card covers
/// this turn and `execution` says how to run it; every `fallback` carries the
/// reason it did not (`cooldown`, `unavailable`, `foreign-card`, `draw-miss`,
/// `draw-timeout`, `no-coding-plan`, `automation`) so the caller can fall back to
/// the session's own selection without guessing.
class HighspeedPrepareResult {
  const HighspeedPrepareResult({
    required this.kind,
    this.reason,
    this.card,
    this.nextDrawAt,
    this.execution,
  });

  final String kind;
  final String? reason;
  final HighspeedCard? card;
  final DateTime? nextDrawAt;
  final Map<String, Object?>? execution;

  bool get accelerated => kind == 'accelerated';

  static HighspeedPrepareResult fromJson(Object? v) {
    if (v is! Map) return const HighspeedPrepareResult(kind: 'fallback');
    final next = v['nextDrawAt'];
    final exec = v['execution'];
    return HighspeedPrepareResult(
      kind: '${v['kind'] ?? 'fallback'}',
      reason: v['reason'] as String?,
      card: HighspeedCard.fromJson(v['card']),
      nextDrawAt: next is num
          ? DateTime.fromMillisecondsSinceEpoch(next.toInt(), isUtc: true)
          : null,
      execution: exec is Map ? exec.cast<String, Object?>() : null,
    );
  }
}

/// `healthy`: the token counts and duration the gateway reports for a card.
class HighspeedHealth {
  const HighspeedHealth({
    required this.cardId,
    this.promptTokens,
    this.completionTokens,
    this.durationSeconds,
  });

  final String cardId;
  final int? promptTokens;
  final int? completionTokens;
  final int? durationSeconds;

  static HighspeedHealth? fromJson(Object? v) {
    if (v is! Map) return null;
    final id = v['cardId'];
    if (id is! String || id.isEmpty) return null;
    int? n(Object? x) => x is num ? x.toInt() : null;
    return HighspeedHealth(
      cardId: id,
      promptTokens: n(v['promptTokens']),
      completionTokens: n(v['completionTokens']),
      durationSeconds: n(v['durationSeconds']),
    );
  }
}

class HighspeedCardApi {
  HighspeedCardApi(this._client);
  final ReevWsClient _client;

  static const channel = 'highspeed-card';

  /// Parameters go out as an argument array, never as a bare object: this
  /// channel is served by `FnChannel`, whose `args()` accepts a list (or
  /// `{args: [...]}`) and refuses any other object with
  /// `proto.invalidPayload`.
  Future<Object?> _call(String cmd, List<Object?> args) =>
      _client.requestArgs('host/$channel/$cmd', args);

  /// The card the host holds right now. Cheap and safe to call on session load:
  /// the service expires its own card before answering.
  Future<HighspeedSnapshot> snapshot() async =>
      HighspeedSnapshot.fromJson(await _call('getSnapshot', const []));

  /// Ask for a card for this turn. [automationId] is the turn's automation, not
  /// the task's: the service gates only on it and answers `fallback/automation`
  /// for an automated turn.
  Future<HighspeedPrepareResult> prepareTurn({
    required String taskId,
    required String providerId,
    required String model,
    String? reasoningLevel,
    int? waitBudgetMs,
    String? automationId,
  }) async {
    final r = await _call('prepareTurn', [
      <String, Object?>{
        'taskId': taskId,
        'providerId': providerId,
        'model': model,
        if (reasoningLevel != null) 'reasoningLevel': reasoningLevel,
        if (waitBudgetMs != null) 'waitBudgetMs': waitBudgetMs,
        if (automationId != null) 'automationId': automationId,
      }
    ]);
    return HighspeedPrepareResult.fromJson(r);
  }

  /// Drop the host's card if it is still [cardId]. False means the host was
  /// holding a different card already, so nothing was dropped.
  Future<bool> invalidateCard(String cardId) async =>
      await _call('invalidateCard', [cardId]) == true;

  /// Ask the gateway whether [cardId] is still healthy. Null when the answer is
  /// not a health payload.
  Future<HighspeedHealth?> healthy(String cardId) async =>
      HighspeedHealth.fromJson(await _call('healthy', [cardId]));
}
