/// Budget and cost side of the usage payload (hub `usage` channel).
///
/// Wire shapes below come from the backend read reported by CI (usage.rs),
/// not from this sandbox. Still UNVERIFIED: the budget_exceeded error
/// envelope on the wire, see [BudgetExceeded.tryParse]. The cost fields on
/// summary rows (costUsd, costEstimated, unpricedCalls) are confirmed by the
/// captured sample in test/usage_real_sample_test.dart. Level strings are
/// confirmed: backend reev-agent-models/src/usage.rs:198-199, Level { Ok,
/// Warn, Exceeded } with as_str "ok" | "warn" | "exceeded".
library;

/// One entry of `budget.get` -> `status[]`:
/// `{scope, key, unit, used, limit, ratio, level, approved}`.
class BudgetRow {
  const BudgetRow({
    required this.scope,
    this.key = '',
    required this.unit,
    this.used,
    this.limit,
    this.ratio,
    required this.level,
    this.approved = false,
  });
  final String scope; // 'session' | 'daily' | global
  final String key;
  final String unit; // 'usd' | 'tokens'
  final double? used;
  final double? limit;
  final double? ratio;
  final String level;
  final bool approved;

  bool get isUsd => unit == 'usd';

  /// Exact compare; [level] is validated to ok|warn|exceeded at parse time.
  bool get exceeded => level == 'exceeded';

  static const levels = {'ok', 'warn', 'exceeded'};

  /// Throws [FormatException] on a row with no unit or an unknown level.
  static BudgetRow? fromJson(Object? raw) {
    if (raw is! Map) return null;
    final unit = raw['unit'];
    if (unit is! String) {
      throw FormatException('budget status: row without a unit');
    }
    final level = raw['level'];
    if (level is! String || !levels.contains(level)) {
      // Never default an unknown level to "ok": that would show a blocked
      // budget as fine. Fail the load so the card shows an error instead.
      throw FormatException('budget status: unrecognised level "$level"');
    }
    return BudgetRow(
      scope: '${raw['scope'] ?? ''}',
      key: '${raw['key'] ?? ''}',
      unit: unit,
      used: _num(raw['used']),
      limit: _num(raw['limit']),
      ratio: _num(raw['ratio']),
      level: level,
      approved: raw['approved'] == true,
    );
  }
}

/// `budget.get` reply: `{budget:{session,daily,tzOffsetMinutes,warnAt},
/// status:[...]}`. The Budget card reads the usd rows of `status`; the
/// tokens rows are kept in [rows] for a later card.
class UsageBudget {
  const UsageBudget({this.rows = const []});
  final List<BudgetRow> rows;

  Iterable<BudgetRow> get usdRows => rows.where((r) => r.isUsd);

  /// The row the card headlines: the DAILY usd row only, the one scope the
  /// card edits. A session row is never promoted to the headline (it would
  /// sit under a "Daily limit" label); with no daily row the card shows
  /// "No limit set". A blocking session row still blocks, see [blockingRow].
  BudgetRow? get primary {
    for (final r in usdRows) {
      if (r.scope == 'daily') return r;
    }
    return null;
  }

  double? get limitUsd => primary?.limit;
  double? get spentUsd => primary?.used;
  /// A daily usd limit exists (what Save edits and Remove clears).
  bool get hasLimit => primary?.limit != null;

  /// A usd row is over its limit and not approved: the next call is refused.
  BudgetRow? get blockingRow {
    for (final r in usdRows) {
      if (r.limit != null && r.exceeded && !r.approved) return r;
    }
    return null;
  }

  bool get blocking => blockingRow != null;

  /// A daily row (any unit) is exceeded and not approved. budget.approve
  /// approves every exceeded row, so approving now also lifts the daily
  /// limit; the card says so before the user taps.
  bool get approveLiftsDaily =>
      rows.any((r) => r.scope == 'daily' && r.exceeded && !r.approved);

  /// Over a limit, but every such row is approved.
  bool get overrunApproved =>
      !blocking && usdRows.any((r) => r.limit != null && r.exceeded && r.approved);

  /// Maps a `budget.get` reply. Null when [raw] is not a map carrying
  /// `status` or `budget` (a hub without the budget channel), so callers say
  /// "unavailable" instead of a fake "no limit".
  static UsageBudget? fromJson(Object? raw) {
    if (raw is! Map) return null;
    if (raw['status'] == null && raw['budget'] == null) return null;
    final st = raw['status'];
    return UsageBudget(rows: [
      if (st is List)
        for (final e in st)
          if (BudgetRow.fromJson(e) case final r?) r,
    ]);
  }
}

/// `budget.set` args: `[{"daily": {"usd": v}}]`; null removes the usd unit.
/// (Set is a patch keyed by scope; values must be > 0; saving a new limit
/// clears all approvals on the backend.)
List<Object?> budgetSetPatch(double? dailyUsd) => [
  {
    'daily': {'usd': dailyUsd},
  },
];

/// `budget.approve` args. The backend requires a sessionId and, once it has
/// one, approves EVERY exceeded row (session and daily, any unit). An empty
/// id passes its validation and would approve the daily rows with no session
/// at all, so an empty or blank id is refused here and never sent.
List<Object?> budgetApproveArgs(String sessionId) {
  if (sessionId.trim().isEmpty) {
    throw ArgumentError.value(sessionId, 'sessionId', 'must not be empty');
  }
  return [
    {'sessionId': sessionId},
  ];
}

/// Outcome of a budget.approve call from the Budget card.
///
/// [dailyLifted] is read from a budget.get AFTER the approve (a row with
/// scope "daily" and approved true), because the backend's `approved` count
/// is the number of Exceeded rows it re-inserted, including ones already
/// approved, and says nothing about what this call newly lifted. The count is
/// used only to decide whether to re-read ([needsReread]); never in text.
/// null means the re-read failed or was skipped for an unknown reason.
class BudgetApproveResult {
  const BudgetApproveResult({this.error, this.dailyLifted});
  final String? error;
  final bool? dailyLifted;

  /// `{"approved": n}`; n == 0 means nothing was exceeded, nothing to re-read.
  static int? countFrom(Object? reply) =>
      reply is Map && reply['approved'] is num ? (reply['approved'] as num).toInt() : null;

  static bool needsReread(int? count) => count == null || count > 0;

  /// The fact the card states: a daily row is approved in the fresh budget.
  static bool dailyApprovedIn(UsageBudget? b) =>
      b != null && b.rows.any((r) => r.scope == 'daily' && r.approved);
}

/// `budget.get` args; sessionId is optional and adds session-scope rows.
List<Object?> budgetGetArgs([String? sessionId]) => [
  {if (sessionId != null) 'sessionId': sessionId},
];

/// The typed form of the backend's `budget_exceeded` hard stop. Carries no
/// amounts of its own: the backend error is a kind plus a message string, so
/// numbers come from a `budget.get` status row (see [UsageBudget.blockingRow])
/// and are filled in by the caller.
class BudgetExceeded implements Exception {
  const BudgetExceeded({this.limitUsd, this.spentUsd});
  final double? limitUsd;
  final double? spentUsd;

  /// Builds the typed state with amounts from the current budget, if blocked.
  factory BudgetExceeded.from(UsageBudget? b) {
    final r = b?.blockingRow;
    return BudgetExceeded(limitUsd: r?.limit, spentUsd: r?.used);
  }

  /// Recognizes the hard stop by substring in the error text ("code: msg",
  /// `reev.error.BUDGET_EXCEEDED`, or the message "<scope> <unit> budget
  /// reached (<used> of <limit>); approve to continue"). The wire envelope
  /// (structured amounts or message only) is NOT confirmed from the source
  /// available here, so this reads the text and nothing else, and amounts
  /// come only from a budget.get status row ([BudgetExceeded.from]). No
  /// second path for structured error fields: it could never be verified.
  ///
  /// Where it matches: the failed turn, `turn.failed.error.message`, which
  /// reads "model error (budget_exceeded): <scope> <unit> budget reached
  /// (<used> of <limit>); approve to continue". A structured field also
  /// exists (`session.updated` model_error, `detail.kind == "budget_exceeded"`)
  /// but is not read here. The unattended-automation budget message
  /// ("budget exceeded: N tokens", with a space) must NOT match: keep the
  /// underscore and the "budget reached ... approve to continue" phrase.
  static BudgetExceeded? tryParse(Object? error) {
    if (error is BudgetExceeded) return error;
    return _isStop('$error') ? const BudgetExceeded() : null;
  }

  static bool _isStop(String s) {
    final t = s.toLowerCase().replaceAll('.', '_');
    return t.contains('budget_exceeded') ||
        (t.contains('budget reached') && t.contains('approve to continue'));
  }

  @override
  String toString() => 'budget_exceeded';
}

/// `$1.23`; `<$0.01` for a real but tiny spend; exact zero is `$0.00`.
String formatUsd(double v) {
  if (v > 0 && v < 0.01) return '<\$0.01';
  return '\$${v.toStringAsFixed(2)}';
}

double? _num(Object? v) => v is num ? v.toDouble() : null;
