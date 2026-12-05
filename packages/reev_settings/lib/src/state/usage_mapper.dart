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
/// - `total.cacheHitRate` is the store's own ratio, 0.0 with no tokens.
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
UsageSnapshot? usageSnapshotFromSummary(
  Object? summary, {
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

  return UsageSnapshot(
    totalTokens: sumTokens,
    peakTokens: peak,
    currentStreak: current,
    longestStreak: longest,
    cacheHitRate: total['cacheHitRate'] is num ? (total['cacheHitRate'] as num).toDouble() : 0.0,
    daily: daily,
    costUsd: sumCost,
    costEstimated: total['costEstimated'] == true,
    unpricedCalls: _int(total['unpricedCalls']),
  );
}

class _Day {
  const _Day(this.tokens, this.calls, this.rollup, this.cost);
  final double? cost;
  final int tokens;
  final int calls;
  final bool rollup;
}

int _int(Object? v) => v is num ? v.toInt() : 0;
