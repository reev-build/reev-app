// Cache hit rate: absent, null or non-finite is unknown (null), never 0.0; a
// reported 0.0 stays 0.0; a value above 1 is a percentage (reference
// CodingPlanUsagePanel.tsx formatCodingPlanRate).
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_settings/reev_settings.dart';

void main() {
  test('cacheRateFromWire', () {
    expect(cacheRateFromWire(null), isNull);
    expect(cacheRateFromWire('0.5'), isNull);
    expect(cacheRateFromWire(double.nan), isNull);
    expect(cacheRateFromWire(double.infinity), isNull);
    expect(cacheRateFromWire(0.0), 0.0, reason: 'a genuine zero stays zero');
    expect(cacheRateFromWire(0.25), 0.25);
    expect(cacheRateFromWire(1), 1.0);
    expect(cacheRateFromWire(87), closeTo(0.87, 1e-12));
    expect(cacheRateFromWire(-0.2), 0.0);
  });

  test('snapshot: absent rate is null, reported zero is zero', () {
    final now = DateTime.utc(2026, 12, 4, 9);
    Map<String, Object?> sum(Map<String, Object?> total) => {
          'total': {'calls': 3, 'totalTokens': 100, ...total},
          'groups': [
            {'key': '2026-12-04', 'calls': 3, 'totalTokens': 100}
          ],
        };
    expect(usageSnapshotFromSummary(sum({}), now: now)!.cacheHitRate, isNull);
    expect(
        usageSnapshotFromSummary(sum({'cacheHitRate': null}), now: now)!
            .cacheHitRate,
        isNull);
    expect(
        usageSnapshotFromSummary(sum({'cacheHitRate': 0.0}), now: now)!
            .cacheHitRate,
        0.0);
    expect(
        usageSnapshotFromSummary(sum({'cacheHitRate': 87}), now: now)!
            .cacheHitRate,
        closeTo(0.87, 1e-12));
  });
}
