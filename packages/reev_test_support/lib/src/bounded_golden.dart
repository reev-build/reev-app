/// A golden comparator that states its own bound, and prints it on every
/// compare.
///
/// The framework's default comparator accepts a difference of up to 0.01 of a
/// frame's pixels - 1%, 3291 pixels on a 390x844 frame - and says nothing about
/// it near the test that relies on it. At that bound a whole element can appear,
/// move or vanish and the compare still passes: the composer's effort pill
/// masters carried a 0.33% chip-row redraw for three days while the gate stayed
/// green (docs/evidence/three-masters-byte-vs-pixel.md).
///
/// So a test that means to pin pixels states the bound itself, and this class is
/// the one place that does it, so the bound, the line it prints and the failure
/// it produces cannot drift apart between files.
library;

import 'dart:io';
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';

/// Compares at [tolerance] and prints `GOLDEN_DIFF` for every compare.
///
/// [tolerance] is a fraction of the master's pixels, the unit
/// [GoldenFileComparator.diffPercent] reports: 0.0001 is 0.01%, about 40 of a
/// 400000-pixel frame. It has to be chosen from a measurement, not a preference
/// - the number to start from is the `diffPercent` this class prints on a run
/// against the masters that are committed - and a bound at or above the
/// framework's 0.01 default is refused, because a compare that loose is the
/// smoke test this class exists to replace.
class BoundedGolden extends LocalFileComparator {
  BoundedGolden(super.testFile, {required this.tolerance})
      : assert(tolerance > 0 && tolerance < 0.01,
            'a bound of $tolerance is not a tightening: the framework default '
            'is 0.01, and a compare that loose is a smoke test');

  /// The most the render may differ from its master, as a fraction of the
  /// master's pixels.
  final double tolerance;

  @override
  Future<bool> compare(Uint8List imageBytes, Uri golden) async {
    final result = await GoldenFileComparator.compareLists(
        imageBytes, await getGoldenBytes(golden));
    final ok = result.passed || result.diffPercent <= tolerance;
    // One line per compare, pass or fail: the gate prints nothing for a pass,
    // so a master that has drifted inside the bound is invisible otherwise.
    // ignore: avoid_print
    print('GOLDEN_DIFF ${golden.pathSegments.last} '
        'diffPercent=${(result.diffPercent * 100).toStringAsFixed(4)}% '
        'bound=${(tolerance * 100).toStringAsFixed(2)}% '
        'passed=${result.passed} accepted=$ok');
    result.dispose();
    if (ok) return true;
    // Let the base class write the failure diff and report the percentage.
    return super.compare(imageBytes, golden);
  }
}

/// Installs a [BoundedGolden] for the test file at [testFile], a path relative
/// to the package directory - the directory `flutter test` runs in, so
/// `test/foo_test.dart` and not an absolute path.
///
/// Call it from `setUpAll` (or from a test, with the previous comparator
/// restored on tear-down) before the first `matchesGoldenFile`.
void useBoundedGolden(String testFile, {required double tolerance}) {
  goldenFileComparator = BoundedGolden(
    Uri.parse('${Directory.current.path}/$testFile'),
    tolerance: tolerance,
  );
}
