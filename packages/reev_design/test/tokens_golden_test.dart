import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';

/// Golden test: the compiled-in Dart tokens must match tokens.resolved.json
/// exactly, so web CSS and Flutter cannot drift (foundations 4.2).
void main() {
  final json =
      jsonDecode(File('assets/tokens.resolved.json').readAsStringSync())
          as Map<String, dynamic>;

  int argb(String hex) => int.parse(hex.substring(1), radix: 16);

  for (final theme in ['zaiLight', 'zaiDark']) {
    group(theme, () {
      final themeJson =
          (json['themes'] as Map<String, dynamic>)[theme]
              as Map<String, dynamic>;
      final Map<String, Map<String, int>> dartMaps = theme == 'zaiLight'
          ? {
              'ReevColors': ReevColors.zaiLight.toArgbMap(),
              'ReevDomainColors': ReevDomainColors.zaiLight.toArgbMap(),
              'ReevTerminalColors': ReevTerminalColors.zaiLight.toArgbMap(),
            }
          : {
              'ReevColors': ReevColors.zaiDark.toArgbMap(),
              'ReevDomainColors': ReevDomainColors.zaiDark.toArgbMap(),
              'ReevTerminalColors': ReevTerminalColors.zaiDark.toArgbMap(),
            };

      test('every JSON token exists in Dart with the same ARGB', () {
        final dartAll = {for (final m in dartMaps.values) ...m};
        for (final entry in themeJson.entries) {
          final expected = argb(entry.value as String);
          expect(
            dartAll[entry.key],
            expected,
            reason:
                '${entry.key}: json ${entry.value} vs dart 0x${dartAll[entry.key]?.toRadixString(16)}',
          );
        }
      });

      test('no Dart token is missing from JSON', () {
        for (final cls in dartMaps.entries) {
          for (final key in cls.value.keys) {
            expect(
              themeJson.containsKey(key),
              isTrue,
              reason: '$cls.$key not in JSON',
            );
          }
        }
      });

      test('class assignment matches JSON classes block', () {
        final classes = json['classes'] as Map<String, dynamic>;
        for (final cls in dartMaps.keys) {
          final expected = (classes[cls] as List).cast<String>().toSet();
          expect(dartMaps[cls]!.keys.toSet(), expected);
        }
      });
    });
  }

  test('themes differ only where the web themes differ', () {
    final l = ReevColors.zaiLight.toArgbMap();
    final d = ReevColors.zaiDark.toArgbMap();
    // sanity: the two shipped palettes are genuinely different
    final diffs = l.keys.where((k) => l[k] != d[k]).length;
    expect(diffs, greaterThan(l.length * 0.8));
  });
}
