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

  test('every english interpolation survives into arabic', () {
    // Parameterised strings ("Continue with $provider") are methods, not
    // getters, so they are absent from `en`/`ar`; scan the whole class body.
    final sen = _strings('ReevOnboardingStrings');
    final sar = _strings('ReevOnboardingStringsAr');
    final withPlaceholders =
        sen.keys.where((k) => _placeholders(sen[k]!).isNotEmpty).length;
    expect(withPlaceholders, greaterThan(5),
        reason: 'interpolation scan found only ' +
            withPlaceholders.toString() +
            ' getters carrying \$placeholders - the check is not reading the catalog');
    final gaps = <String>[];
    sen.forEach((k, v) {
      final a = sar[k];
      if (a == null || _placeholderGaps.contains(k)) return;
      final want = _placeholders(v);
      if (!_placeholders(a).containsAll(want)) {
        gaps.add('$k: english $want, arabic ${_placeholders(a)}');
      }
    });
    expect(gaps, isEmpty, reason: 'interpolations lost in arabic: $gaps');
  });

  // onboarding's catalog carries no ICU plural strings, so plural-category
  // parity has nothing to evaluate here. Tripwire, not a check.
  test('the catalog carries no ICU plurals', () {
    final plural = en.keys.where((k) => en[k]!.contains(', plural')).toList();
    expect(plural, isEmpty,
        reason: 'an ICU plural appeared in ReevOnboardingStrings ($plural): write '
            'the plural-category parity test for this catalog before shipping it');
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

// ---- placeholder parity -------------------------------------------------------
// A placeholder that survives in English and vanishes in Arabic is not a wording
// defect: it is a value that disappears from the screen. Onboarding's catalog
// interpolates in Dart ("Continue with $provider"), not with brace placeholders,
// so the scan looks for $name and ${name}.
/// Every string in a class body: plain getters and parameterised methods alike.
Map<String, String> _strings(String name) {
  final start = _src.indexOf('class $name ');
  final next = _src.indexOf('\nclass ', start + 1);
  final body = _src.substring(start, next < 0 ? _src.length : next);
  final re = RegExp(
      r"String\s+(?:get\s+)?(\w+)\s*(?:\([^)]*\))?\s*=>\s*'((?:[^'\\]|\\.)*)'");
  return {for (final m in re.allMatches(body)) m.group(1)!: m.group(2)!};
}

Set<String> _placeholders(String v) => {
      for (final m in RegExp(r'\$\{?(\w+)\}?').allMatches(v)) m.group(1)!,
      // A value can arrive through a wrapper call, e.g. the Arabic
      // 'جارٍ النقل... ${percentRun(progress)}': the variable is still
      // interpolated, so read the identifiers inside the braces too. A wrapper
      // that drops its argument (percentRun(0)) leaves the variable out of this
      // set and the parity check below goes red.
      for (final m in RegExp(r'\$\{([^}]*)\}').allMatches(v))
        for (final a in RegExp(r'[A-Za-z_]\w*').allMatches(m.group(1)!))
          a.group(0)!,
    };

/// Arabic that has lost an English placeholder. Reported to the Arabic sweep on
/// 2026-12-06; remove a name when its Arabic is corrected.
const _placeholderGaps = <String>{};
