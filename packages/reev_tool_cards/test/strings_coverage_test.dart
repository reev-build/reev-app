// The catalogs are the package's only source of user-visible words, and
// nothing checked them. A key added to en and forgotten in ar falls back to
// English in the language Ahmed reads, with every test green.
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';

/// Every key the package asks for: a literal first argument to t() or f(),
/// including the arms of a ternary, which is how most of the dynamic ones
/// appear. Commented-out text cannot match because the pattern needs the call.
Set<String> callSiteKeys() {
  final out = <String>{};
  final call = RegExp(r"\.(?:t|f)\(([^,)]{0,120})");
  for (final f in Directory('lib/src')
      .listSync(recursive: true)
      .whereType<File>()
      .where((f) => f.path.endsWith('.dart'))) {
    for (final m in call.allMatches(f.readAsStringSync())) {
      for (final k in RegExp(r"'([a-z][A-Za-z0-9_]*)'").allMatches(m.group(1)!)) {
        out.add(k.group(1)!);
      }
    }
  }
  return out;
}

void main() {
  final en = ToolStrings.keysFor('en');
  final ar = ToolStrings.keysFor('ar');

  test('en and ar define the same keys', () {
    expect(en.length, greaterThan(150), reason: 'the catalogs have to load');
    expect(ar.difference(en), isEmpty, reason: 'in ar only: ${ar.difference(en)}');
    expect(en.difference(ar), isEmpty,
        reason: 'in en only, so Arabic falls back to English: '
            '${en.difference(ar)}');
  });

  test('every key a call site asks for exists in both catalogs', () {
    final used = callSiteKeys();
    expect(used.length, greaterThan(50), reason: 'the scan has to see the calls');
    final missingEn = used.difference(en);
    final missingAr = used.difference(ar);
    expect(missingEn, isEmpty, reason: 'asked for but not defined: $missingEn');
    expect(missingAr, isEmpty,
        reason: 'asked for but missing from ar, so it renders in English: '
            '$missingAr');
  });

  test('the check can fail', () {
    // A key that is not in either catalog, and one that is in both.
    expect(en.contains('__no_such_key__'), isFalse);
    expect(en.contains('failed'), isTrue);
    expect(ar.contains('failed'), isTrue);
  });
}
