import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/testing.dart';

/// The exporter lives in tool/, which is outside test/, so the package's
/// test/flutter_test_config.dart does not reach it: that lookup starts at the
/// test file's own directory. Without this file the export runs on the
/// framework's stand-in font and writes Ahem boxes - every glyph a filled
/// rectangle - which is a PNG of the right size that cannot be compared with
/// any master. Same loader as the package's own goldens use, so an export and
/// a master are drawn with the same faces.
Future<void> testExecutable(FutureOr<void> Function() testMain) async {
  TestWidgetsFlutterBinding.ensureInitialized();
  await loadReevTestFonts();
  await testMain();
}
