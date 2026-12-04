import 'package:flutter_test/flutter_test.dart';
import 'package:reev_settings/reev_settings.dart';

Map<String, Object?> day(String k, int tokens, {int calls = 1, bool rollup = false}) => {
      'key': k,
      'calls': calls,
      if (!rollup) 'totalTokens': tokens,
      if (rollup) ...{'rollup': true, 'inputTokens': tokens - 5, 'outputTokens': 3, 'cacheReadTokens': 1, 'cacheCreationTokens': 1},
    };

void main() {
  final now = DateTime.utc(2026, 12, 4, 9);
  test('empty store is a success with no snapshot, never fixture numbers', () {
    expect(
      usageSnapshotFromSummary({
        'total': {'calls': 0, 'totalTokens': 0, 'cacheHitRate': 0.0, 'costUsd': 0.0},
        'groups': [],
        'topSessions': [],
      }, now: now),
      isNull,
    );
  });

  test('maps total, zero-fills gaps, peak and streaks', () {
    final s = usageSnapshotFromSummary({
      'total': {'calls': 9, 'totalTokens': 1000, 'cacheHitRate': 0.25},
      'groups': [
        day('2026-11-30', 100),
        day('2026-12-01', 400),
        day('2026-12-03', 300),
        day('2026-12-04', 200),
      ],
    }, now: now)!;
    expect(s.totalTokens, 1000); // sum of day rows
    expect(s.cacheHitRate, 0.25);
    expect(s.daily.sublist(s.daily.length - 5), [100, 400, 0, 300, 200]);
    expect(s.daily.length, 14); // padded to a 14-day window
    expect(s.peakTokens, 400);
    expect(s.longestStreak, 2);
    expect(s.currentStreak, 2); // 12-03 and 12-04
  });

  test('current streak survives an idle today, resets after a longer gap', () {
    final g = {
      'total': {'calls': 2, 'totalTokens': 2},
      'groups': [day('2026-12-02', 1), day('2026-12-03', 1)],
    };
    expect(usageSnapshotFromSummary(g, now: now)!.currentStreak, 2);
    expect(usageSnapshotFromSummary(g, now: DateTime.utc(2026, 12, 6))!.currentStreak, 0);
  });

  test('rollup rows: tokens from parts, raw row wins a duplicate key', () {
    final s = usageSnapshotFromSummary({
      'total': {'calls': 3, 'totalTokens': 50},
      'groups': [
        day('2026-12-03', 30),
        day('2026-12-03', 10, rollup: true),
        day('2026-12-04', 15, rollup: true),
      ],
    }, now: now)!;
    expect(s.daily.sublist(12), [30, 15]);
    expect(s.totalTokens, 45); // day rows, not total.totalTokens (50)
  });

  test('unreadable day key throws instead of guessing dates', () {
    expect(
      () => usageSnapshotFromSummary({
        'total': {'calls': 1},
        'groups': [day('nope', 1)],
      }, now: now),
      throwsFormatException,
    );
  });

  test('series is capped to the last 90 days but peak and streak see all', () {
    final groups = [
      for (var i = 0; i < 100; i++)
        day(DateTime.utc(2026, 8, 26).add(Duration(days: i)).toIso8601String().substring(0, 10), i == 0 ? 999 : 1),
    ];
    final s = usageSnapshotFromSummary({'total': {'calls': 100, 'totalTokens': 1}, 'groups': groups}, now: DateTime.utc(2026, 12, 3))!;
    expect(s.daily.length, 90);
    expect(s.peakTokens, 999);
    expect(s.longestStreak, 100);
  });
}
