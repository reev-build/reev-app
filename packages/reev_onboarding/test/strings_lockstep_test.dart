// ReevOnboardingStringsAr is a second catalog: 113 hand-written Arabic getters,
// selected at runtime by Localizations.maybeLocaleOf, outside app_ar.arb and so
// invisible to check_i18n. Dart has no reflection, so this test reads the two
// class bodies out of the source and checks them against each other. It fails
// on the case that matters: a getter added to the English class and not
// overridden in Arabic, which ships as English text in an Arabic sign-in.
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';

final _src = File('lib/src/onboarding_strings.dart').readAsStringSync();

String _classBody(String name) {
  final start = _src.indexOf('class $name ');
  if (start < 0) throw StateError('class $name not found');
  final next = _src.indexOf('\nclass ', start + 1);
  return _src.substring(start, next < 0 ? _src.length : next);
}

Map<String, String> _getters(String name) => {
      for (final m in RegExp(r"String get (\w+)\s*=>\s*'((?:[^'\\]|\\.)*)'")
          .allMatches(_classBody(name)))
        m.group(1)!: m.group(2)!,
    };

/// Values that are the same in both languages on purpose: product names and a
/// filename. Anything else that still equals its English string is a fallback.
const _sameOnPurpose = {
  'loginApiKeyProviderZai', // Z.ai
  'loginApiKeyProviderBigmodel', // BigModel
  'stepAgentsFile', // AGENTS.md
  'finishSummaryAgentsFile', // AGENTS.md
};

/// Getters nothing reads today. Reported to the Arabic sweep; delete each name
/// from this list when the getter goes.
const _knownUnread = {
  'migrationConfirmCloseConfirm',
  'migrationConfirmCloseDescription',
  'migrationConfirmCloseTitle',
  'wizardDialogDescription',
  'wizardDialogTitle',
};

bool _placeholderOnly(String v) =>
    !RegExp(r'[A-Za-z\u0600-\u06FF]')
        .hasMatch(v.replaceAll(RegExp(r'\{[^}]*\}'), ''));

void main() {
  final en = _getters('ReevOnboardingStrings');
  final ar = _getters('ReevOnboardingStringsAr');

  test('the catalogs are non-trivial', () {
    expect(en.length, greaterThan(50), reason: 'english getters found: ${en.length}');
    expect(ar.length, greaterThan(50), reason: 'arabic getters found: ${ar.length}');
  });

  test('every english getter has an arabic override', () {
    final missing = en.keys.where((k) => !ar.containsKey(k)).toList()..sort();
    expect(missing, isEmpty, reason: 'no arabic for: $missing');
  });

  test('no arabic override is left at the english string', () {
    final same = <String>[];
    en.forEach((k, v) {
      final a = ar[k];
      if (a != null &&
          a == v &&
          !_placeholderOnly(v) &&
          !_sameOnPurpose.contains(k)) {
        same.add('$k = "$v"');
      }
    });
    expect(same, isEmpty, reason: 'arabic is the english fallback: $same');
  });

  test('no arabic value is empty', () {
    final bad = ar.entries.where((e) => e.value.trim().isEmpty).map((e) => e.key).toList()..sort();
    expect(bad, isEmpty, reason: 'empty arabic: $bad');
  });

  test('every getter is read somewhere in lib', () {
    final buf = StringBuffer();
    for (final e in Directory('lib').listSync(recursive: true)) {
      if (e is File &&
          e.path.endsWith('.dart') &&
          !e.path.endsWith('onboarding_strings.dart')) {
        buf.write(e.readAsStringSync());
      }
    }
    final src = buf.toString();
    final dead = en.keys
        .where((k) => !src.contains('.$k') && !_knownUnread.contains(k))
        .toList()
      ..sort();
    expect(dead, isEmpty, reason: 'getters nothing reads: $dead');
  });
}
