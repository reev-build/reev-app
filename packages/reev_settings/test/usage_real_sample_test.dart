import 'package:flutter_test/flutter_test.dart';
import 'package:reev_settings/reev_settings.dart';

/// Fixture built from a real captured host/usage/summary reply (BE, device
/// run): raw group rows carry every field; rollup rows are the short shape
/// (no okCalls, no totalTokens, no latency, rollup:true).
void main() {
  final raw = {
    'calls': 2, 'okCalls': 2, 'errorCalls': 0, 'cancelledCalls': 0, 'inputTokens': 2100,
    'outputTokens': 540, 'cacheReadTokens': 16000, 'cacheCreationTokens': 300,
    'reasoningTokens': 0, 'totalTokens': 18940, 'cacheHitRate': 0.8695652173913043,
    'errorRate': 0.0, 'costUsd': 0.0, 'costEstimated': true, 'pricedCalls': 0,
    'planCalls': 0, 'unpricedCalls': 2, 'estimatedCalls': 0, 'latencyAvgMs': 2100,
    'latencyP50Ms': 2100, 'latencyP95Ms': 2100, 'ttftAvgMs': 420, 'ttftP95Ms': 420,
    'bytesUp': 0, 'bytesDown': 0, 'retries': 0,
  };
  final now = DateTime.utc(2026, 12, 4, 9);

  test('real sample: raw day row + short rollup rows (no totalTokens, no null crash)', () {
    final s = usageSnapshotFromSummary({
      'range': 'all',
      'groupBy': 'day',
      'total': raw,
      'groups': [
        {
          'key': '2026-12-01', 'rollup': true, 'calls': 3, 'errorCalls': 0,
          'inputTokens': 100, 'outputTokens': 50, 'cacheReadTokens': 20,
          'cacheCreationTokens': 10, 'reasoningTokens': 0, 'costUsd': 0.0, 'cacheHitRate': 0.1,
        },
        {...raw, 'key': '2026-12-04'},
      ],
      'topSessions': [],
      'alerts': [],
      'priceSnapshotId': '',
    }, now: now)!;
    expect(s.daily.sublist(s.daily.length - 4), [180, 0, 0, 18940]); // rollup tokens from parts; gap zero-filled
    expect(s.totalTokens, 180 + 18940); // sum of day rows, not total.totalTokens
    expect(s.cacheHitRate, closeTo(0.8695652173913043, 1e-12));
    expect(s.peakTokens, 18940);
    expect(s.currentStreak, 1);
    expect(s.longestStreak, 1);
  });

  test('device-clock 1970 sample key maps without error and keeps a 90-day series', () {
    final s = usageSnapshotFromSummary({
      'total': raw,
      'groups': [{...raw, 'key': '1970-04-11'}],
    }, now: now)!;
    expect(s.totalTokens, 18940);
    expect(s.daily.length, 90);
    expect(s.peakTokens, 18940);
  });
}
