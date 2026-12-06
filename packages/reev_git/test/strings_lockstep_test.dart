// gitStringsEn and gitStringsAr are a second catalog: machine-drafted Arabic
// held in Dart, keyed by the original REEV message ids, outside app_ar.arb and
// therefore invisible to check_i18n. These tests are the only thing keeping the
// two halves honest - a key added to one map and not the other is the failure
// that would otherwise ship silently as an English string in Arabic UI.
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_git/src/strings_data.dart';

String _libSource() {
  final buf = StringBuffer();
  for (final e in Directory('lib').listSync(recursive: true)) {
    if (e is File && e.path.endsWith('.dart') && !e.path.endsWith('strings_data.dart')) {
      buf.write(e.readAsStringSync());
    }
  }
  return buf.toString();
}

/// True when the value carries no letters at all - a bare placeholder like
/// '{files}' is legitimately identical in both languages.
bool _isPlaceholderOnly(String v) =>
    !RegExp(r'[A-Za-z\u0600-\u06FF]').hasMatch(v.replaceAll(RegExp(r'\{[^}]*\}'), ''));

void main() {
  // Without this, every assertion below is isEmpty on a computed difference set
  // and an empty import would pass them all. git carries 197 keys per language.
  test('the catalogs are non-trivial', () {
    expect(gitStringsEn.length, greaterThan(150),
        reason: 'english map came back with ' +
            gitStringsEn.length.toString() +
            ' entries - the import is empty and the rest of this file proves nothing');
    expect(gitStringsAr.length, greaterThan(150),
        reason: 'arabic map came back with ' +
            gitStringsAr.length.toString() +
            ' entries - the import is empty and the rest of this file proves nothing');
  });

  test('en and ar carry the same key set', () {
    final missingAr = gitStringsEn.keys.where((k) => !gitStringsAr.containsKey(k)).toList()..sort();
    final missingEn = gitStringsAr.keys.where((k) => !gitStringsEn.containsKey(k)).toList()..sort();
    expect(missingAr, isEmpty, reason: 'keys with no Arabic: $missingAr');
    expect(missingEn, isEmpty, reason: 'keys with no English: $missingEn');
  });

  test('no value is empty or blank in either language', () {
    final bad = <String>[];
    gitStringsEn.forEach((k, v) { if (v.trim().isEmpty) bad.add('en $k'); });
    gitStringsAr.forEach((k, v) { if (v.trim().isEmpty) bad.add('ar $k'); });
    expect(bad, isEmpty, reason: 'empty values: $bad');
  });

  test('no Arabic value is still the English string', () {
    final same = <String>[];
    for (final k in gitStringsEn.keys) {
      final en = gitStringsEn[k]!;
      final ar = gitStringsAr[k];
      if (ar == null) continue;
      if (en == ar && !_isPlaceholderOnly(en)) same.add('$k = "$en"');
    }
    expect(same, isEmpty,
        reason: 'Arabic equals English, so the Arabic is a fallback: $same');
  });

  test('every key is referenced by the code that renders it', () {
    final src = _libSource();
    final dead = <String>[];
    for (final k in gitStringsEn.keys) {
      if (src.contains("'$k'")) continue;
      // dynamic lookups build the id at runtime, e.g. 'git.conflict.choice.${...}'
      var covered = false;
      for (var i = k.indexOf('.'); i != -1; i = k.indexOf('.', i + 1)) {
        if (src.contains("'${k.substring(0, i + 1)}")) { covered = true; break; }
      }
      if (!covered) dead.add(k);
    }
    expect(dead, isEmpty, reason: 'keys nothing reads: $dead');
  });
}
