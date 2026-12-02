import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/testing.dart';

const _gw = int.fromEnvironment('GOLDEN_W', defaultValue: 390);

class _WidthComparator extends LocalFileComparator {
  _WidthComparator(super.testFile);
  @override
  Uri getTestUri(Uri key, int? version) {
    final k = key.toString();
    final hasW = RegExp(r'_(390|412|430)\.png$').hasMatch(k);
    if (_gw == 390 || hasW) return super.getTestUri(key, version);
    return super.getTestUri(
      Uri.parse(k.replaceFirst(RegExp(r'\.png$'), '_$_gw.png')),
      version,
    );
  }
}

Future<void> testExecutable(FutureOr<void> Function() testMain) async {
  TestWidgetsFlutterBinding.ensureInitialized();
  await loadReevTestFonts();
  final base = goldenFileComparator;
  if (base is LocalFileComparator) {
    goldenFileComparator = _WidthComparator(Uri.parse('${base.basedir}x.dart'));
  }
  await testMain();
}
