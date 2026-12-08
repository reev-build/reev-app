/// Test helper shared by every package that renders REEV widgets in
/// goldens/widget tests. Import `package:reev_design/testing.dart` and call
/// `await loadReevTestFonts()` from your `flutter_test_config.dart`:
///
/// ```dart
/// Future<void> testExecutable(FutureOr<void> Function() testMain) async {
///   TestWidgetsFlutterBinding.ensureInitialized();
///   await loadReevTestFonts();
///   await testMain();
/// }
/// ```
///
/// It registers the bundled fonts under the SAME prefixed family names the
/// app sees at runtime (`packages/reev_design/Noto Sans` ...), so tests
/// exercise the real font resolution rather than a test-only alias.
library;

import 'dart:convert';
import 'dart:io';

import 'package:flutter/foundation.dart' show visibleForTesting;
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

const _fontDir = 'assets/fonts';

Future<ByteData> _asset(String file) async {
  // Inside reev_design itself the key is plain; as a dependency it is
  // package-prefixed.
  for (final key in [
    'packages/reev_design/$_fontDir/$file',
    '$_fontDir/$file',
  ]) {
    try {
      return await rootBundle.load(key);
    } catch (_) {}
  }
  throw StateError('reev_design font asset not found: $file');
}

Future<void> loadReevTestFonts({
  bool materialIcons = true,
  bool katex = true,
}) async {
  Future<void> load(String family, List<String> files) async {
    final loader = FontLoader('packages/reev_design/$family');
    for (final f in files) {
      loader.addFont(_asset(f));
    }
    await loader.load();
  }

  await load('Noto Sans', ['NotoSans-Variable.ttf']);
  await load('Noto Sans Arabic', [
    'NotoSansArabic-Regular.ttf',
    'NotoSansArabic-Bold.ttf',
  ]);
  await load('Noto Kufi Arabic', ['NotoKufiArabic-Bold.ttf']);
  await load('Noto Sans Symbols', ['NotoSansSymbols-Regular.ttf']);
  await load('monospace', ['NotoSansMono-Variable.ttf']);
  if (materialIcons) {
    final f = _materialIconsFont();
    final loader = FontLoader('MaterialIcons')
      ..addFont(Future.value(ByteData.sublistView(f.readAsBytesSync())));
    await loader.load();
  }
  if (katex) await loadKatexFonts();
}

/// The Material icons font, which ships with the SDK rather than with any
/// package, so it cannot be loaded through [rootBundle] like the assets above.
///
/// Resolve the SDK root from `FLUTTER_ROOT` when it is set, otherwise from the
/// running Dart VM, which lives at `<root>/bin/cache/dart-sdk/bin/dart`. Throw
/// when the font is not there. Skipping the load instead - which is what this
/// did, behind an `existsSync` - draws every `Icon` in the frame as tofu with
/// nothing in the run saying so, and a golden recorded that way differs from
/// one recorded with the icons present.
File _materialIconsFont() => resolveMaterialIconsFont(_sdkRoots());

/// [resolveMaterialIconsFont] with the roots handed in, so the failure can be
/// tested without an environment that happens to lack an SDK.
@visibleForTesting
File resolveMaterialIconsFont(Iterable<String> roots) {
  final tried = <String>[];
  for (final root in roots) {
    final f = File(
      '$root/bin/cache/artifacts/material_fonts/MaterialIcons-Regular.otf',
    );
    tried.add(f.path);
    if (f.existsSync()) return f;
  }
  throw StateError(
    'Material icons font not found. Tried:\n  ${tried.join('\n  ')}\n'
    'Set FLUTTER_ROOT to the Flutter SDK directory.',
  );
}

/// Candidate Flutter SDK roots, best first: the environment, then the VM's own
/// location (`<root>/bin/cache/dart-sdk/bin/dart`, five parents up).
Iterable<String> _sdkRoots() sync* {
  final env = Platform.environment['FLUTTER_ROOT'];
  if (env != null && env.isNotEmpty) yield env;
  final root = sdkRootOf(Platform.resolvedExecutable);
  if (root != env) yield root;
}

/// The SDK root that owns [executablePath], the Dart VM living inside it at
/// `<root>/bin/cache/dart-sdk/bin/dart`: five levels up from the file, not from
/// its parent. Stopping one level early yields `<root>/bin`, and the icons
/// lookup built on it then misses a font that is there.
@visibleForTesting
String sdkRootOf(String executablePath) {
  var dir = File(executablePath).parent;
  for (var i = 0; i < 4; i++) {
    final up = dir.parent;
    if (up.path == dir.path) break;
    dir = up;
  }
  return dir.path;
}

/// Registers every font family a dependency package declares in its pubspec,
/// by reading the app's FontManifest. Families keep their runtime names
/// (`packages/<pkg>/<family>`), so widgets from that package render with their
/// real glyphs in goldens. Packages that are not dependencies are skipped.
Future<void> loadPackageFonts(String package) async {
  final List<dynamic> manifest;
  try {
    manifest =
        json.decode(await rootBundle.loadString('FontManifest.json'))
            as List<dynamic>;
  } catch (_) {
    return;
  }
  final prefix = 'packages/$package/';
  for (final entry in manifest) {
    final family = (entry as Map)['family'] as String;
    if (!family.startsWith(prefix)) continue;
    final loader = FontLoader(family);
    for (final f in entry['fonts'] as List<dynamic>) {
      loader.addFont(rootBundle.load((f as Map)['asset'] as String));
    }
    await loader.load();
  }
}

/// KaTeX fonts of flutter_math_fork (markdown math). No-op when the app does
/// not depend on it.
Future<void> loadKatexFonts() => loadPackageFonts('flutter_math_fork');

/// Which way the chevron painted inside [box] points, read from a captured
/// frame instead of from the IconData.
///
/// A directional glyph has two failure modes that look the same to a widget
/// test: the constant is right and the render is right, or the constant is
/// right and the framework mirrors it a second time, or a hand-picked constant
/// already points the mirrored way. A test on `Icon.icon` only sees the first
/// and passes for the other two, so this measures the pixels.
///
/// Capture a `RepaintBoundary` at device pixel ratio 1.0 (so one pixel is one
/// logical pixel) and pass its raw RGBA bytes, the frame width, and the glyph's
/// rect in that frame.
///
/// A chevron's arms meet at its point: the side carrying the point has ink only
/// near the vertical centre, while the open side carries ink at the very top.
/// The measurement keeps only the glyph's own darkest pixels (a card behind it
/// dithers by a unit or two, and counting that would let the background decide
/// the answer), takes their bounding box, and asks which side of that box the
/// ink's top edge is on. Ink starting on the left means the point is on the
/// right.
///
/// Throws [StateError] when there is too little ink, or when the two sides start
/// within a row of each other: a blank capture, a misplaced box and a glyph that
/// is not a chevron all fail here instead of answering a direction.
AxisDirection glyphPointsIn(ByteData frame, int width, Rect box) {
  final height = frame.lengthInBytes ~/ 4 ~/ width;
  final search = box.inflate(2);
  final x0 = search.left.round().clamp(0, width - 1);
  final x1 = search.right.round().clamp(x0 + 1, width);
  final y0 = search.top.round().clamp(0, height - 1);
  final y1 = search.bottom.round().clamp(y0 + 1, height);
  int at(int x, int y) => (y * width + x) * 4;
  int packed(int i) =>
      frame.getUint8(i) << 24 |
      frame.getUint8(i + 1) << 16 |
      frame.getUint8(i + 2) << 8 |
      frame.getUint8(i + 3);
  // Background is the most common colour in the box, not a corner sample: a
  // chevron's arm reaches a corner in one direction or the other, so a corner
  // sample is sometimes ink and the mask comes out inverted.
  final counts = <int, int>{};
  for (var y = y0; y < y1; y++) {
    for (var x = x0; x < x1; x++) {
      final k = packed(at(x, y));
      counts[k] = (counts[k] ?? 0) + 1;
    }
  }
  var bgKey = 0;
  var bgCount = -1;
  for (final e in counts.entries) {
    if (e.value > bgCount) {
      bgKey = e.key;
      bgCount = e.value;
    }
  }
  final bg = [
    (bgKey >> 24) & 0xFF,
    (bgKey >> 16) & 0xFF,
    (bgKey >> 8) & 0xFF,
    bgKey & 0xFF,
  ];
  int diff(int x, int y) {
    final i = at(x, y);
    var d = 0;
    for (var c = 0; c < 4; c++) {
      d += (frame.getUint8(i + c) - bg[c]).abs();
    }
    return d;
  }

  var maxDiff = 0;
  for (var y = y0; y < y1; y++) {
    for (var x = x0; x < x1; x++) {
      final d = diff(x, y);
      if (d > maxDiff) maxDiff = d;
    }
  }
  // The stroke, not the background's texture: a card behind the glyph dithers by
  // a unit or two, and a thin antialiased stroke peaks far above its own average,
  // so the cut sits well above the dither and well below the peak.
  final strong = maxDiff ~/ 6 < 24 ? 24 : maxDiff ~/ 6;
  var minX = width;
  var maxX = -1;
  var ink = 0;
  for (var y = y0; y < y1; y++) {
    for (var x = x0; x < x1; x++) {
      if (diff(x, y) < strong) continue;
      ink++;
      if (x < minX) minX = x;
      if (x > maxX) maxX = x;
    }
  }
  if (ink < 6 || maxX - minX < 2) {
    throw StateError('too little ink to read a direction in $box '
        '(ink=$ink, span=${maxX - minX}, strongest=$maxDiff): the frame does not '
        'have the glyph where the box says it is');
  }

  // Where the ink starts, and on which side: a chevron's top edge is its open
  // side, because the arms travel down and inward to meet at the point. So the
  // mean x of the topmost rows, against the middle of the glyph, says which way
  // the point lies. This reads a small glyph as well as a large one, where
  // splitting into halves would have too few columns to say anything.
  var top = -1;
  for (var y = y0; y < y1 && top < 0; y++) {
    for (var x = minX; x <= maxX; x++) {
      if (diff(x, y) >= strong) {
        top = y;
        break;
      }
    }
  }
  var sum = 0.0;
  var n = 0;
  for (var y = top; y < top + 2 && y < y1; y++) {
    for (var x = minX; x <= maxX; x++) {
      if (diff(x, y) >= strong) {
        sum += x;
        n++;
      }
    }
  }
  if (top < 0 || n == 0) {
    throw StateError('no ink to read a direction in $box');
  }
  final topX = sum / n;
  final mid = (minX + maxX) / 2;
  if ((topX - mid).abs() < 1.0) {
    throw StateError('the ink in $box does not read as a chevron: its top edge '
        'starts at x=${topX.toStringAsFixed(1)} on a glyph centred at '
        '${mid.toStringAsFixed(1)}');
  }
  return topX < mid ? AxisDirection.right : AxisDirection.left;
}
