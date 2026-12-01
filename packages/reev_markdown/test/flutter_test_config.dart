import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/testing.dart';

Future<void> testExecutable(FutureOr<void> Function() testMain) async {
  TestWidgetsFlutterBinding.ensureInitialized();
  await loadReevTestFonts(); // Noto, MaterialIcons and KaTeX (katex: true by default)
  await testMain();
}
