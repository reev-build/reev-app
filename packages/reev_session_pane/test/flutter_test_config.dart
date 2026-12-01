import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/testing.dart';

/// Single shared font loader from reev_design (no copied loader here).
Future<void> testExecutable(FutureOr<void> Function() testMain) async {
  TestWidgetsFlutterBinding.ensureInitialized();
  await loadReevTestFonts();
  await testMain();
}
