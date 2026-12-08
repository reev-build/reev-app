import 'package:flutter_test/flutter_test.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

// How close to the top of the loaded history a page starts loading. The
// reference fetches two viewports early rather than when the reader arrives
// (packages/ui/src/v4/timelineScrollAnchor.ts:277-300: LOAD_OLDER_TRIGGER_PX =
// 64, LOAD_OLDER_PREFETCH_VIEWPORTS = 2, historyPrefetchTriggerPx). The scroll
// listener in TimelineView uses this function to decide, so pinning it pins the
// rule: at 24px from the top the list stalled and the "Load older" button was
// what the reader met.

void main() {
  test('two viewports of lead time, never less than 64px', () {
    // A phone viewport: two of them is the trigger.
    expect(historyPrefetchTriggerPx(915), 1830);
    expect(historyPrefetchTriggerPx(412), 824);
    // Below the flat floor, the floor wins.
    expect(historyPrefetchTriggerPx(20), kLoadOlderTriggerPx);
    expect(historyPrefetchTriggerPx(32), 64);
    // Exactly at the floor either way.
    expect(historyPrefetchTriggerPx(31.9), 64);
    expect(historyPrefetchTriggerPx(32.1), 64.2);
  });

  test('an unmeasured or nonsense viewport falls back to the flat 64px', () {
    expect(historyPrefetchTriggerPx(0), 64);
    expect(historyPrefetchTriggerPx(-10), 64);
    expect(historyPrefetchTriggerPx(double.infinity), 64);
    expect(historyPrefetchTriggerPx(double.nan), 64);
  });

  test('the decision the scroll listener makes, at the same positions', () {
    // A 915-tall viewport: 1830 of lead time, content 2685 tall.
    const vp = 915.0, max = 2685.0;
    bool at(double pixels) => shouldLoadOlderAt(
        pixels: pixels, maxScrollExtent: max, viewportHeight: vp);

    expect(at(40), isFalse, reason: 'near the newest end, nothing to load');
    expect(at(max - 1830 + 200), isTrue,
        reason: 'two viewports of lead time, not 24px');
    // The same position was silent under the old rule, which is the defect.
    expect(max - 1830 + 200 < max - 24, isTrue);
    expect(at(max), isTrue);
    // A list that does not scroll never loads.
    expect(
        shouldLoadOlderAt(pixels: 0, maxScrollExtent: 0, viewportHeight: vp),
        isFalse);
  });
}
