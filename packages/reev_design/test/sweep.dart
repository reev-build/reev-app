import 'dart:io';

import 'package:flutter_test/flutter_test.dart';

/// True when the suite runs under tool/reduced_motion_sweep.sh.
final bool sweepReduced = Platform.environment['REEV_REDUCE_MOTION'] == '1';

/// A test that asserts motion-ON behavior (animation frames, slides, fades)
/// or pixel-compares an animation frame. Skipped under the reduced-motion
/// sweep; the reduced-motion equivalents have their own tests (reduced:
/// groups in motion_widgets_test, work_bar_test, ...).
void motionOnTestWidgets(
  String description,
  Future<void> Function(WidgetTester tester) body,
) {
  testWidgets(description, body, skip: sweepReduced);
}
