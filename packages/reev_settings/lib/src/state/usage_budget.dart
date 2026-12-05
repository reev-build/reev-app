/// Budget and cost side of the usage payload (hub `usage` channel).
///
/// Wire shapes below come from the backend read reported by CI (usage.rs),
/// not from this sandbox. Still UNVERIFIED here: the exact `level` strings
/// (Level::as_str), see [BudgetRow.exceeded]; and the budget_exceeded error
/// envelope on the wire, see [BudgetExceeded.tryParse]. The cost fields on
/// summary rows (costUsd, costEstimated, unpricedCalls) are confirmed by the
/// captured sample in test/usage_real_sample_test.dart.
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
    this.level = '',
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

  /// UNVERIFIED level strings: the real values live in the backend's
  /// Level::as_str. Matches any level containing "exceed" (case-insensitive),
  /// and falls back to ratio >= 1 so a different spelling still blocks the
  /// right rows. Replace with an exact compare once as_str is confirmed.
  bool get exceeded =>
      level.toLowerCase().contains('exceed') || (ratio != null && ratio! >= 1);

  static BudgetRow? fromJson(Object? raw) {
    if (raw is! Map) return null;
    final unit = raw['unit'];
    if (unit is! String) return null;
    return BudgetRow(
      scope: '${raw['scope'] ?? ''}',
      key: '${raw['key'] ?? ''}',
      unit: unit,
      used: _num(raw['used']),
      limit: _num(raw['limit']),
      ratio: _num(raw['ratio']),
      level: '${raw['level'] ?? ''}',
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

  /// The row the card headlines: the daily usd row when present (the scope
  /// the card edits), else the first usd row (e.g. a session row).
  BudgetRow? get primary {
    final usd = usdRows.toList();
    for (final r in usd) {
      if (r.scope == 'daily') return r;
    }
    return usd.isEmpty ? null : usd.first;
  }

  double? get limitUsd => primary?.limit;
  double? get spentUsd => primary?.used;
  bool get hasLimit => usdRows.any((r) => r.limit != null);

  /// A usd row is over its limit and not approved: the next call is refused.
  BudgetRow? get blockingRow {
    for (final r in usdRows) {
      if (r.limit != null && r.exceeded && !r.approved) return r;
    }
    return null;
  }

  bool get blocking => blockingRow != null;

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

/// `budget.approve` args. The backend requires a sessionId.
List<Object?> budgetApproveArgs(String sessionId) => [
  {'sessionId': sessionId},
];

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
  /// reached (<used> of <limit>); approve to continue") or in a map's
  /// code/kind/message. The wire envelope was not seen from here, so this
  /// stays a substring match and never reads amounts from the error.
  static BudgetExceeded? tryParse(Object? error) {
    if (error is BudgetExceeded) return error;
    if (error is Map) {
      final inner = error['error'] is Map ? error['error'] as Map : error;
      for (final k in ['code', 'kind', 'message']) {
        if (_isStop('${inner[k] ?? ''}')) return const BudgetExceeded();
      }
      return null;
    }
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
