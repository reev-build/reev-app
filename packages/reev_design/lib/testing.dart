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

import 'package:flutter/services.dart';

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
    final root =
        Platform.environment['FLUTTER_ROOT'] ??
        File(Platform.resolvedExecutable).parent.parent.parent.parent.path;
    final f = File(
      '$root/bin/cache/artifacts/material_fonts/MaterialIcons-Regular.otf',
    );
    if (f.existsSync()) {
      final loader = FontLoader('MaterialIcons')
        ..addFont(Future.value(ByteData.sublistView(f.readAsBytesSync())));
      await loader.load();
    }
  }
  if (katex) await loadKatexFonts();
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
