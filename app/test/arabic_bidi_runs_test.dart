// Three shapes that break inside an Arabic paragraph, each measured in a
// rendered RTL frame before this file existed:
//
//  1. Isolating the PARTS of a compound run instead of the run. ⁨42⁩% renders
//     "%42" because the sign is left to the paragraph direction, and ⁨3⁩/⁨5⁩
//     renders "5/3" because the two values swap around the separator. The fix
//     is one isolate around the compound run: ⁨42%⁩, ⁨3/5⁩.
//  2. A bare '$x%' built in code, which has the same problem anywhere the Text
//     is not pinned LTR.
//  3. A backticked slash path with a break opportunity after each slash: the
//     token splits mid-path and the leading "`/" strands on the previous line.
//     A word joiner (U+2060) after each slash keeps the token whole; isolating
//     it does not, because isolation changes order, not line breaking.
//
// Every check fails naming the string or the file:line it found.
import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';

const _fsi = '\u2068';
const _pdi = '\u2069';
const _wj = '\u2060';

/// Keys of the Arabic map literals the packages maintain by hand, keyed
/// '<path>::<key>' so a failure names the file.
Map<String, String> _packageArabicStrings() {
  final out = <String, String>{};
  final start =
      RegExp(r'(?:static\s+)?const\s+(\w+)\s*=\s*(?:<String,\s*String>)?\s*\{');
  final pair = RegExp(r"'([A-Za-z0-9_.\-]+)':\s*'((?:[^'\\]|\\.)*)'");
  for (final entity in Directory('../packages').listSync(recursive: true)) {
    if (entity is! File || !entity.path.endsWith('.dart')) continue;
    if (entity.path.contains('/gen/') || entity.path.contains('/test/')) {
      continue;
    }
    final src = entity.readAsStringSync();
    for (final m in start.allMatches(src)) {
      final name = m.group(1)!;
      final isArabicMap = name == '_ar' || name.endsWith('Ar');
      if (!isArabicMap) continue;
      final open = src.indexOf('{', m.start);
      var depth = 0;
      var end = open;
      for (var i = open; i < src.length; i++) {
        if (src[i] == '{') depth++;
        if (src[i] == '}') {
          depth--;
          if (depth == 0) {
            end = i;
            break;
          }
        }
      }
      final body = src.substring(open + 1, end);
      for (final p in pair.allMatches(body)) {
        out['${entity.path}::${p.group(1)}'] = p.group(2)!;
      }
    }
  }
  return out;
}

Map<String, String> _catalogArabicStrings() {
  final out = <String, String>{};
  for (final entity in Directory('../packages').listSync(recursive: true)) {
    if (entity is! File || !entity.path.endsWith('app_ar.arb')) continue;
    // dev/pseudo_pkg is the pseudolocale fixture used to exercise text growth;
    // it is generated from the English keys and never ships, so it is not copy.
    if (entity.path.contains('/dev/pseudo_pkg/')) continue;
    final json = jsonDecode(entity.readAsStringSync()) as Map<String, dynamic>;
    json.forEach((k, v) {
      if (v is String) out['${entity.path}::$k'] = v;
    });
  }
  return out;
}

void main() {
  final arabic = <String, String>{
    ..._catalogArabicStrings(),
    ..._packageArabicStrings(),
  };

  test('the scan found the Arabic strings', () {
    expect(arabic.length, greaterThan(1000),
        reason: 'the scan found ${arabic.length} strings, so it is no longer '
            'reading the catalogs; fix the discovery, not the copy');
  });

  test('no Arabic string isolates the parts of a compound run', () {
    // Two isolated values with a neutral separator between them, or an isolated
    // value with the percent sign left outside it.
    final partsThenSeparator =
        RegExp('$_pdi\\s*[/%:-]\\s*$_fsi');
    final signOutside = RegExp('$_pdi\\s*%');
    // A sign belongs to the number it signs, so it sits inside the isolate:
    // '+12 -3' is one run, and a plus left outside is the same defect with a
    // different character. Signs on both ends go inside too.
    final signGluedOutside = RegExp('[+\u2212-]$_fsi|$_pdi[+\u2212-]');
    final offenders = <String>[];
    arabic.forEach((key, value) {
      if (partsThenSeparator.hasMatch(value) ||
          signOutside.hasMatch(value) ||
          signGluedOutside.hasMatch(value)) {
        offenders.add('$key -> $value');
      }
    });
    expect(offenders, isEmpty,
        reason: 'these isolate the parts of a compound run. Wrap the whole run '
            'instead - one isolate around 42%, around 3/5, around the command '
            'with its flags - so only its placement in the sentence is left to '
            'bidi:\n${offenders.join('\n')}');
  });

  test('no Arabic string leaves a backticked path breakable at its slashes', () {
    final backticked = RegExp('`([^`]*)`');
    final offenders = <String>[];
    arabic.forEach((key, value) {
      for (final m in backticked.allMatches(value)) {
        final path = m.group(1)!;
        if (!path.contains('/')) continue;
        // Every slash must be followed by a word joiner, or the line can break
        // there and strand half the token.
        for (var i = 0; i < path.length; i++) {
          if (path[i] != '/') continue;
          final next = i + 1 < path.length ? path[i + 1] : '';
          if (next != _wj) {
            offenders.add('$key -> $value');
            break;
          }
        }
      }
    });
    expect(offenders, isEmpty,
        reason: 'these carry a path that can break mid-token. Put a word joiner '
            '(U+2060) after each slash inside the backticks:\n'
            '${offenders.join('\n')}');
  });

  // Code-built percents that are not prose laid out in an Arabic paragraph.
  // Each entry is '<path suffix>|<line fragment>'. The exclusion covers only
  // that line, and every entry has to still match something, so a stale
  // exclusion fails the test instead of quietly widening the hole.
  const notProse = <String, String>{
    r'onboarding_strings.dart|Migrating... $progress%':
        'the English value of the same key; English copy does not change',
    r'reev_composer/lib/src/view.dart|Uploading $pct%':
        'English fallback for a build with no catalog; the catalog message '
            'itself isolates the run',
    r'reev_doc_preview/lib/src/xlsx.dart|_fmtNum((num * 100)':
        'a spreadsheet cell value, not a sentence: isolating it would change '
            'the cell text a person copies out',
    r'reev_appearance.dart|final pct':
        'a semantics label handed to the screen reader, never laid out in a '
            'paragraph, so no bidi reordering happens to it',
    r'reev_feedback.dart|value == null ? null':
        'a slider semantics value, spoken, never laid out in a paragraph',
  };

  test('no code builds a percent string without isolating the run', () {
    final literal = RegExp(r"'[^'\n]*\$[^'\n]*%'");
    final offenders = <String>[];
    final used = <String>{};
    for (final root in ['../packages', '../app']) {
      for (final entity in Directory(root).listSync(recursive: true)) {
        if (entity is! File || !entity.path.endsWith('.dart')) continue;
        final path = entity.path;
        if (path.contains('/gen/') || path.contains('/test/')) continue;
        final lines = entity.readAsLinesSync();
        for (var i = 0; i < lines.length; i++) {
          final line = lines[i];
          if (!literal.hasMatch(line)) continue;
          if (line.contains('isolate(') || line.contains('isolateRun(')) {
            continue;
          }
          String? excluded;
          notProse.forEach((key, reason) {
            final bar = key.indexOf('|');
            final suffix = key.substring(0, bar);
            final fragment = key.substring(bar + 1);
            if (path.endsWith(suffix) && line.contains(fragment)) {
              used.add(key);
              excluded = reason;
            }
          });
          if (excluded != null) continue;
          offenders.add('$path:${i + 1}  ${line.trim()}');
        }
      }
    }
    final stale = notProse.keys.where((k) => !used.contains(k)).toList();
    expect(stale, isEmpty,
        reason: 'these exclusions no longer match a line, so delete them:\n'
            '${stale.join('\n')}');
    expect(offenders, isEmpty,
        reason: 'these build a percent with the sign outside any isolate, which '
            'draws "%42" in an Arabic paragraph. Wrap the run: '
            "percentRun(value), or isolate('\$value%'):\n${offenders.join('\n')}");
  });
}
