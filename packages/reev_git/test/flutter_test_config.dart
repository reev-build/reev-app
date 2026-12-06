import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/testing.dart';

const _gw = int.fromEnvironment('GOLDEN_W', defaultValue: 390);

// A golden that only matches in the zone it was cut in is not a golden, it is a
// timestamp. The masters in this package were cut in UTC, and GitStrings
// formats local fields, so every host pins the clock (see support.dart's
// GitStringsScope). Do not re-cut a master to match your laptop's zone: pin the
// clock, or the next machine inherits the same red.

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
