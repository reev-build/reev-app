import 'dart:async';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/testing.dart';

/// REEV_REDUCE_MOTION=1 runs the whole suite with the platform
/// "disable animations" accessibility feature on, so every widget any test
/// pumps is exercised under reduced motion (tool/reduced_motion_sweep.sh).
Future<void> testExecutable(FutureOr<void> Function() testMain) async {
  final binding = TestWidgetsFlutterBinding.ensureInitialized();
  await loadReevTestFonts();
  if (Platform.environment['REEV_REDUCE_MOTION'] == '1') {
    setUp(() {
      binding.platformDispatcher.accessibilityFeaturesTestValue =
          const FakeAccessibilityFeatures(disableAnimations: true);
    });
    tearDown(binding.platformDispatcher.clearAccessibilityFeaturesTestValue);
  }
  await testMain();
}
