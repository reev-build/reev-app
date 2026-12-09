import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';

/// No two catalog keys may carry the same English with Arabic that differs only
/// in diacritics.
///
/// This is the residue left once the hand-maintained maps are gone: two keys
/// meaning the same thing, spelled twice, so a reader sees "غدا" in one place
/// and "غدًا" in another. Two spellings of one word are a translation defect
/// that compiles, which is why it needs a check rather than a reviewer.
void main() {
  test('no catalog key pair differs from another only in Arabic diacritics', () {
    final en = jsonDecode(File('lib/l10n/app_en.arb').readAsStringSync())
        as Map<String, dynamic>;
    final ar = jsonDecode(File('lib/l10n/app_ar.arb').readAsStringSync())
        as Map<String, dynamic>;

    // Harakat, tanween, shadda, sukun, superscript alef, Quranic marks, tatweel.
    final diacritics = RegExp(r'[\u0640\u064B-\u065F\u0670\u06D6-\u06ED]');
    String bare(String s) => s.replaceAll(diacritics, '');

    final byEn = <String, List<String>>{};
    for (final e in en.entries) {
      if (e.key.startsWith('@') || e.value is! String) continue;
      final a = ar[e.key];
      if (a is! String) continue;
      byEn.putIfAbsent(e.value as String, () => []).add(e.key);
    }

    final collisions = <String>[];
    for (final keys in byEn.values) {
      if (keys.length < 2) continue;
      for (var i = 0; i < keys.length; i++) {
        for (var j = i + 1; j < keys.length; j++) {
          final a = ar[keys[i]] as String;
          final b = ar[keys[j]] as String;
          if (a != b && bare(a) == bare(b)) {
            collisions.add('${keys[i]} "$a" vs ${keys[j]} "$b"');
          }
        }
      }
    }
    // Zero. The three words that used to be spelled two ways are settled:
    // collapse and progress took the shadda (طيّ, التقدّم) and modified took the fatha
    // before it (معدَّل), each the form most of its keys already used. The
    // أداة/أداةً ICU pair went earlier, when the tool-count many form took the
    // accusative singular Arabic wants after 11-99.
    //
    // So this is a plain isEmpty now, and it should stay one: a new key that
    // spells an existing word with different diacritics fails here, and the
    // fix is to give the new key the Arabic that is already in the catalog.
    expect(collisions, isEmpty,
        reason: 'the same English with Arabic that differs only in diacritics '
            'is one word spelled twice; give the new key the existing Arabic. '
            'Currently:\n${collisions.join('\n')}');
  });
}
