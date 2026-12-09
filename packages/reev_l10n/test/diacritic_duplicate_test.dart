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
    // Measured on the tree this landed on: 9 collisions, 3 words - collapse
    // (طي / طيّ), modified (معدَّل / معدّل) and progress (التقدّم / التقدم). The
    // أداة / أداةً ICU pair is gone: all five tool-count keys now use the
    // accusative singular Arabic wants after 11-99. None of the remaining nine
    // involves a sessionPane key, so the map move added none. The ratchet is a
    // count rather than a list on purpose: a list of key names goes stale the
    // moment one of them is fixed, while a count only stops the number from
    // growing. When the three words are settled, drop the number to 0 and this
    // becomes a plain isEmpty.
    expect(collisions.length, lessThanOrEqualTo(9),
        reason: 'the same English with Arabic that differs only in diacritics '
            'is one word spelled twice; give the new key the existing Arabic. '
            'Currently:\n${collisions.join('\n')}');
  });
}
