// PaneStrings is the session pane's own catalog: 544 keys in each language, held
// as private const maps in lib/src/l10n/strings.dart and selected by
// PaneStrings.of(context). It is outside app_ar.arb, so check_i18n never sees it,
// and PaneStrings.t returns the key itself when a lookup misses - a missing
// translation therefore renders as a camelCase id in the UI. Dart has no
// reflection and the maps are library-private, so this test reads the source.
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';

final _src = File('lib/src/l10n/strings.dart').readAsStringSync();

Map<String, String> _map(String name) {
  final start = _src.indexOf('static const $name = {');
  if (start < 0) throw StateError('map $name not found');
  final open = _src.indexOf('{', start);
  final close = _src.indexOf('\n  };', open);
  final body = _src.substring(open, close < 0 ? _src.length : close);
  return {
    for (final m in RegExp(r"'((?:[^'\\]|\\.)*)'\s*:\s*'((?:[^'\\]|\\.)*)'").allMatches(body))
      m.group(1)!: m.group(2)!,
  };
}

bool _placeholderOnly(String v) =>
    !RegExp(r'[A-Za-z\u0600-\u06FF]')
        .hasMatch(v.replaceAll(RegExp(r'\{[^}]*\}'), ''));

/// Same in both languages on purpose: a keyboard shortcut, a product name, a
/// fixture example and a trace label. Anything else equal to its English string
/// is a fallback.
const _sameOnPurpose = {
  'newTaskShortcut', // Ctrl+N
  'reevAgent', // Reev Agent
  'chatToolCallWorkflowSaveRunNamePlaceholder', // pr-layered-review
  'errCopyTraceId', // TraceID: {traceId}
};

/// Arabic-only keys, reported to the Arabic sweep on 2026-12-06. Remove each
/// name here when the English key lands.
const _arabicOnly = {
  'chatToolCallWorkflowTimelineOpenScript',
  'errBiz1005',
};

/// Arabic still carrying the English sentence, reported to the sweep on
/// 2026-12-06 (needs a translation, which is the owner's call). Remove when it
/// is translated.
const _untranslated = {
  'wfSaveArgsShowAll', // "Show all {count} arguments"
};

void main() {
  final en = _map('_en');
  final ar = _map('_ar');

  test('the catalogs are non-trivial', () {
    expect(en.length, greaterThan(200), reason: 'english keys: ${en.length}');
    expect(ar.length, greaterThan(200), reason: 'arabic keys: ${ar.length}');
  });

  test('en and ar carry the same key set', () {
    final missingAr = en.keys.where((k) => !ar.containsKey(k)).toList()..sort();
    final missingEn = ar.keys
        .where((k) => !en.containsKey(k) && !_arabicOnly.contains(k))
        .toList()
      ..sort();
    expect(missingAr, isEmpty, reason: 'keys with no arabic (would render as the key): $missingAr');
    expect(missingEn, isEmpty, reason: 'keys with no english: $missingEn');
  });

  test('no value is empty in either language', () {
    final bad = <String>[];
    en.forEach((k, v) { if (v.trim().isEmpty) bad.add('en $k'); });
    ar.forEach((k, v) { if (v.trim().isEmpty) bad.add('ar $k'); });
    expect(bad, isEmpty, reason: 'empty values: $bad');
  });

  test('no arabic value is still the english string', () {
    final same = <String>[];
    en.forEach((k, v) {
      final a = ar[k];
      if (a != null &&
          a == v &&
          !_placeholderOnly(v) &&
          !_sameOnPurpose.contains(k) &&
          !_untranslated.contains(k)) {
        same.add('$k = "$v"');
      }
    });
    expect(same, isEmpty, reason: 'arabic is the english fallback: $same');
  });
}
