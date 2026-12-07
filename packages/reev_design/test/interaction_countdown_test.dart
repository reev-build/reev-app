import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';

/// Port of the reference's countdown arithmetic
/// (packages/ui/src/TaskInteractionBadge.tsx:58-69 at 82a618d4): the ring only
/// fills once the window has opened, and it counts down from the window's start
/// to its deadline.
void main() {
  test('no window means no countdown', () {
    expect(reevInteractionCountdownProgress(null, null, 1000), isNull);
    expect(reevInteractionCountdownProgress(0, null, 1000), isNull);
    expect(reevInteractionCountdownProgress(null, 2000, 1000), isNull);
  });

  test('before the window opens there is nothing to draw', () {
    // visibleAt 2000, deadline 12000: at 1500 the prompt is still in its
    // hidden grace, so the badge shows the mark with no fill.
    expect(reevInteractionCountdownProgress(2000, 12000, 1500), isNull);
  });

  test('the fill runs from the window start to its deadline', () {
    expect(reevInteractionCountdownProgress(2000, 12000, 2000), 1.0);
    expect(reevInteractionCountdownProgress(2000, 12000, 7000), 0.5);
    expect(reevInteractionCountdownProgress(2000, 12000, 12000), 0.0);
  });

  test('past the deadline it stays empty rather than going negative', () {
    expect(reevInteractionCountdownProgress(2000, 12000, 60000), 0.0);
  });

  test('a zero-width window does not divide by zero', () {
    expect(reevInteractionCountdownProgress(5000, 5000, 5000), 0.0);
  });
}
