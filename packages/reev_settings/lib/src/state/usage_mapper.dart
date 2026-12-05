import 'settings_state.dart';

/// Maps the hub `host/usage/summary` reply (called with range "all" and
/// groupBy "day") to the Usage section's [UsageSnapshot].
///
/// Returns null for an empty store (`total.calls == 0` and no day groups),
/// which the page renders as its empty state. Never invents numbers.
///
/// Field semantics, read from the Rust store (usage.rs) and taken as
/// defined, not recomputed:
/// - `totalTokens` is the sum of the merged day rows (same rows as the
///   chart), NOT `total.totalTokens`: the store's total counts raw events
///   only and is smaller than the day rows once rollups exist.
/// - `total.cacheHitRate` is the store's own ratio. Absent, null or non-finite
///   maps to null (unknown), never 0.0; a reported 0.0 stays 0.0. A value above
///   1 is a percentage and is divided by 100 (reference formatCodingPlanRate).
/// - Day keys are UTC days (the store's tzOffsetMinutes is never set by the
///   app), so the series, peak and streaks are UTC days.
/// - groupBy "day" has no zero-fill: gaps are filled here with 0.
/// - Cost: `costUsd` is summed over the same merged day rows (a rollup row
///   carries costUsd too). null when no row has the field. `costEstimated`
///   and `unpricedCalls` come from `total`; unpriced calls are excluded from
///   the cost, so the UI marks the figure approximate when either is set.
/// - Rollup rows (`rollup: true`, reduced field set, no totalTokens) may
///   duplicate a raw row's key. Merge by key: a raw row wins, a rollup
///   row's tokens are the sum of its token parts.
///
/// A malformed day key throws [FormatException] so the page shows an error
/// instead of a chart built on guessed dates.
/// How many model rows the page lists before the tail is summed into one
/// "other models" row.
const usageModelRowCap = 5;

/// Cache hit rate off the wire as a 0..1 ratio, or null when unknown.
/// Reference `CodingPlanUsagePanel.tsx` formatCodingPlanRate: null or
/// non-finite is unknown, and a value above 1 is a percentage.
double? cacheRateFromWire(Object? v) {
  if (v is! num) return null;
  final d = v.toDouble();
  if (!d.isFinite) return null;
  final r = d > 1 ? d / 100 : d;
  return r < 0 ? 0 : r;
}

UsageSnapshot? usageSnapshotFromSummary(
  Object? summary, {
  Object? modelSummary,
  DateTime? now,
  int maxDays = 90,
  int minDays = 14,
}) {
  final root = summary is Map ? summary : const {};
  final total = root['total'] is Map ? root['total'] as Map : const {};
  final groups = root['groups'] is List ? root['groups'] as List : const [];
  if (_int(total['calls']) == 0 && groups.isEmpty) return null;

  // key (UTC midnight) -> (tokens, calls, fromRollup)
  final days = <DateTime, _Day>{};
  for (final g in groups) {
    if (g is! Map) continue;
    final key = '${g['key'] ?? ''}';
    final day = key.length >= 10 ? DateTime.tryParse('${key.substring(0, 10)}T00:00:00Z') : null;
    if (day == null) {
      throw FormatException('usage summary: unreadable day key "$key"');
    }
    final rollup = g['rollup'] == true;
    final tokens = g['totalTokens'] != null
        ? _int(g['totalTokens'])
        : _int(g['inputTokens']) +
            _int(g['outputTokens']) +
            _int(g['cacheReadTokens']) +
            _int(g['cacheCreationTokens']);
    final cost = g['costUsd'] is num ? (g['costUsd'] as num).toDouble() : null;
    final next = _Day(tokens, _int(g['calls']), rollup, cost);
    final prev = days[day];
    if (prev == null || (prev.rollup && !next.rollup)) days[day] = next;
  }

  final n = (now ?? DateTime.now()).toUtc();
  final today = DateTime.utc(n.year, n.month, n.day);
  var daily = <int>[];
  var active = <bool>[];
  if (days.isNotEmpty) {
    final first = days.keys.reduce((a, b) => a.isBefore(b) ? a : b);
    var last = days.keys.reduce((a, b) => a.isAfter(b) ? a : b);
    if (today.isAfter(last)) last = today;
    for (var d = first; !d.isAfter(last); d = DateTime.utc(d.year, d.month, d.day + 1)) {
      final v = days[d];
      daily.add(v?.tokens ?? 0);
      active.add(v != null && (v.calls > 0 || v.tokens > 0));
    }
  }

  var longest = 0, run = 0;
  for (final a in active) {
    run = a ? run + 1 : 0;
    if (run > longest) longest = run;
  }
  // Current streak: consecutive active days ending today, or yesterday when
  // today has no calls yet.
  var i = active.length - 1;
  if (i >= 0 && !active[i]) i--;
  var current = 0;
  while (i >= 0 && active[i]) {
    current++;
    i--;
  }

  var sumTokens = 0;
  double? sumCost;
  for (final d in days.values) {
    sumTokens += d.tokens;
    if (d.cost != null) sumCost = (sumCost ?? 0) + d.cost!;
  }
  var peak = 0;
  for (final v in daily) {
    if (v > peak) peak = v;
  }
  // A first-week series is padded on the left with empty days so the chart
  // always shows a window (last [minDays] days ending today), not one bar.
  if (daily.length < minDays) daily = [...List.filled(minDays - daily.length, 0), ...daily];
  if (daily.length > maxDays) daily = daily.sublist(daily.length - maxDays);

  // Per-model shares come from a second call with groupBy "model". Rows with
  // the same key are summed: a key here is a model, not a day, so a raw row
  // and an older rollup row for the same model cover different days.
  final byModel = <String, UsageModelRow>{};
  if (modelSummary is Map && modelSummary['groups'] is List) {
    for (final g in modelSummary['groups'] as List) {
      if (g is! Map) continue;
      final key = '${g['key'] ?? ''}';
      final tokens = g['totalTokens'] != null
          ? _int(g['totalTokens'])
          : _int(g['inputTokens']) +
              _int(g['outputTokens']) +
              _int(g['cacheReadTokens']) +
              _int(g['cacheCreationTokens']);
      final prev = byModel[key];
      byModel[key] = UsageModelRow(
        key: key,
        tokens: (prev?.tokens ?? 0) + tokens,
        calls: (prev?.calls ?? 0) + _int(g['calls']),
        inputTokens: (prev?.inputTokens ?? 0) + _int(g['inputTokens']),
        outputTokens: (prev?.outputTokens ?? 0) + _int(g['outputTokens']),
        cacheReadTokens: (prev?.cacheReadTokens ?? 0) + _int(g['cacheReadTokens']),
        cacheCreationTokens:
            (prev?.cacheCreationTokens ?? 0) + _int(g['cacheCreationTokens']),
      );
    }
  }
  final modelRows = byModel.values.toList()
    ..sort((a, b) => b.tokens.compareTo(a.tokens));
  var modelTotal = 0;
  for (final m in modelRows) {
    modelTotal += m.tokens;
  }
  UsageModelRow? other;
  if (modelRows.length > usageModelRowCap) {
    var t = 0, cl = 0, i = 0, o = 0, cr = 0, cc = 0;
    for (final m in modelRows.sublist(usageModelRowCap)) {
      t += m.tokens;
      cl += m.calls;
      i += m.inputTokens;
      o += m.outputTokens;
      cr += m.cacheReadTokens;
      cc += m.cacheCreationTokens;
    }
    other = UsageModelRow(
      key: '',
      tokens: t,
      calls: cl,
      inputTokens: i,
      outputTokens: o,
      cacheReadTokens: cr,
      cacheCreationTokens: cc,
      share: modelTotal <= 0 ? 0 : t / modelTotal,
    );
  }
  // Ranked sessions with the store's own reasons. Never padded, never
  // turned into a count: the store sends at most five.
  final topSessions = <UsageTopSession>[];
  if (root['topSessions'] is List) {
    for (final s in root['topSessions'] as List) {
      if (s is! Map) continue;
      final id = '${s['sessionId'] ?? ''}';
      if (id.isEmpty) continue;
      final tokens = s['totalTokens'] != null
          ? _int(s['totalTokens'])
          : _int(s['inputTokens']) +
              _int(s['outputTokens']) +
              _int(s['cacheReadTokens']) +
              _int(s['cacheCreationTokens']);
      topSessions.add(UsageTopSession(
        sessionId: id,
        tokens: tokens,
        calls: _int(s['calls']),
        why: [
          for (final w in (s['why'] is List ? s['why'] as List : const []))
            '$w',
        ],
        costUsd: s['costUsd'] is num ? (s['costUsd'] as num).toDouble() : null,
      ));
    }
  }

  final shares = _shareOf(modelRows, modelTotal);

  return UsageSnapshot(
    totalTokens: sumTokens,
    peakTokens: peak,
    currentStreak: current,
    longestStreak: longest,
    cacheHitRate: cacheRateFromWire(total['cacheHitRate']),
    daily: daily,
    costUsd: sumCost,
    costEstimated: total['costEstimated'] == true,
    unpricedCalls: _int(total['unpricedCalls']),
    calls: _int(total['calls']),
    activeDays: active.where((a) => a).length,
    models: shares,
    otherModels: other,
    topSessions: topSessions,
    fetchedAt: now ?? DateTime.now(),
  );
}

/// The listed rows with their share of [total], largest first. A share of 0
/// when the store sent no tokens at all, never a division by zero.
List<UsageModelRow> _shareOf(List<UsageModelRow> rows, int total) => [
  for (final m in rows.take(usageModelRowCap))
    UsageModelRow(
      key: m.key,
      tokens: m.tokens,
      calls: m.calls,
      inputTokens: m.inputTokens,
      outputTokens: m.outputTokens,
      cacheReadTokens: m.cacheReadTokens,
      cacheCreationTokens: m.cacheCreationTokens,
      share: total <= 0 ? 0 : m.tokens / total,
    ),
];

class _Day {
  const _Day(this.tokens, this.calls, this.rollup, this.cost);
  final double? cost;
  final int tokens;
  final int calls;
  final bool rollup;
}

int _int(Object? v) => v is num ? v.toInt() : 0;
