// Reference formatContextCacheHitRateLabel (contextUsage.tsx:117-139 @82a618d4): null for
// unknown or below 0.78, else a percent with at most one fraction digit.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_composer/src/context_usage.dart';
import 'package:reev_l10n/reev_l10n.dart';

void main() {
  test('threshold constant is the reference 0.78', () {
    expect(kCacheHitRateDisplayThreshold, 0.78);
  });
  test('hidden when unknown or below the threshold', () {
    expect(cacheHitRateLabel(null), isNull);
    expect(cacheHitRateLabel(double.nan), isNull);
    expect(cacheHitRateLabel(0.0), isNull);
    expect(cacheHitRateLabel(0.779), isNull);
  });
  test('shown at or above the threshold, one decimal, no trailing .0', () {
    // The label is one isolated run (percentRun) so an Arabic paragraph cannot
    // put the sign on the wrong side of the number; the isolates are invisible
    // where the text is drawn LTR.
    expect(stripIsolates(cacheHitRateLabel(0.78)!), '78%');
    expect(stripIsolates(cacheHitRateLabel(0.8695)!), '87%');
    expect(stripIsolates(cacheHitRateLabel(0.8654)!), '86.5%');
    expect(stripIsolates(cacheHitRateLabel(1.0)!), '100%');
    expect(cacheHitRateLabel(0.8654), percentRun('86.5'));
  });
}
