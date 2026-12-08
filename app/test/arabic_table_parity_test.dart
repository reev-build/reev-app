// Every hand-maintained Arabic string map must carry exactly the keys its
// English sibling carries.
//
// The failure this closes: ScreenStrings' Arabic map was six keys short of its
// English map, and because t() falls back to the English value, the Arabic build
// drew "Custom", "Monthly" and "Cron expression" while every test stayed green.
// A golden cut from that run compares equal to itself forever, so the only way
// to see it is to read the keys against each other.
//
// The pairs are discovered from source rather than listed here, so the next
// package that adds an en/ar map is covered without anyone remembering this
// file exists: a pair is any two map literals under packages/<pkg>/lib whose
// names differ only by an En/Ar or _en/_ar suffix.
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';

final _mapStart = RegExp(
    r'(?:static\s+)?const\s+(\w+)\s*=\s*(?:<String,\s*String>)?\s*\{');
final _keyLine = RegExp(r"'([^']+)'\s*:");

/// 'gitStringsAr' -> ('gitStrings', 'ar'); '_en' -> ('_', 'en'); null otherwise.
(String, String)? _stem(String name) {
  if (name == '_en' || name == '_ar') return ('_', name.substring(1));
  if (name.length > 2 && name.endsWith('En')) {
    return (name.substring(0, name.length - 2), 'en');
  }
  if (name.length > 2 && name.endsWith('Ar')) {
    return (name.substring(0, name.length - 2), 'ar');
  }
  return null;
}

/// The body of the map literal that starts at or after [from].
String _blockAt(String src, int from) {
  final open = src.indexOf('{', from);
  var depth = 0;
  for (var i = open; i < src.length; i++) {
    if (src[i] == '{') depth++;
    if (src[i] == '}') {
      depth--;
      if (depth == 0) return src.substring(open + 1, i);
    }
  }
  return src.substring(open + 1);
}

void main() {
  test('every hand-maintained ar map carries the same keys as its en sibling',
      () {
    final root = Directory('../packages');
    expect(root.existsSync(), isTrue,
        reason: 'run this from the app package, where ../packages holds the '
            'workspace');

    final pairs = <String, Map<String, Set<String>>>{};
    for (final entity in root.listSync(recursive: true)) {
      if (entity is! File || !entity.path.endsWith('.dart')) continue;
      final path = entity.path;
      if (path.contains('/gen/') ||
          path.contains('/test/') ||
          path.contains('/.dart_tool/')) {
        continue;
      }
      final src = entity.readAsStringSync();
      for (final m in _mapStart.allMatches(src)) {
        final stem = _stem(m.group(1)!);
        if (stem == null) continue;
        final (name, side) = stem;
        final keys = _keyLine
            .allMatches(_blockAt(src, m.start))
            .map((k) => k.group(1)!)
            .toSet();
        pairs.putIfAbsent('$path::$name', () => {'en': {}, 'ar': {}})[side] =
            keys;
      }
    }

    final problems = <String>[];
    var compared = 0;
    for (final entry in pairs.entries) {
      final en = entry.value['en']!;
      final ar = entry.value['ar']!;
      if (en.isEmpty || ar.isEmpty) continue; // one-sided: not a pair
      compared++;
      final missing = en.difference(ar).toList()..sort();
      final extra = ar.difference(en).toList()..sort();
      if (missing.isEmpty && extra.isEmpty) continue;
      problems.add('${entry.key}\n'
          '  in the English map but not the Arabic one, so an Arabic build '
          'draws the English value: ${missing.join(', ')}\n'
          '  in the Arabic map but not the English one: ${extra.join(', ')}');
    }

    expect(compared, greaterThanOrEqualTo(6),
        reason: 'only $compared en/ar pairs were found, so this guard is no '
            'longer looking at the tables; check the discovery, not the tables');
    expect(problems, isEmpty,
        reason: 'these hand-maintained tables drifted. Add the missing key to '
            'the Arabic map with real Arabic (never a copy of the English '
            'value), or drop the key from both maps if nothing renders it:\n\n'
            '${problems.join('\n\n')}');
  });
}
