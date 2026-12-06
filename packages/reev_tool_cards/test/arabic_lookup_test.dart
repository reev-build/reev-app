import 'package:flutter_test/flutter_test.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';

/// The Arabic catalog is a private map and `t` falls back to English on a
/// miss. That combination means a card can be handed `ToolStrings('ar')` and
/// still draw English, and every per-card Arabic test in this package passes
/// because it asserts the strings it was given, not the ones the card chose.
///
/// So this test guards the lookup itself, over the whole catalog rather than a
/// hand-written list of keys: a hand-written list goes stale the week somebody
/// adds a key, and then it covers nothing.
void main() {
  final ar = ToolStrings.catalogFor('ar');
  final en = ToolStrings.catalogFor('en');

  test('the Arabic catalog is real and larger than the English one is not', () {
    // Control: without this, an empty or truncated map makes every loop below
    // vacuous and the suite reports green on nothing.
    expect(ar.length, greaterThan(200), reason: 'Arabic catalog looks truncated');
    expect(en.length, greaterThan(200), reason: 'English catalog looks truncated');
  });

  test('every Arabic key resolves to the Arabic entry, not to English', () {
    final wrong = <String, String>{};
    for (final key in ar.keys) {
      final resolved = ToolStrings('ar').t(key);
      if (resolved != ar[key]) wrong[key] = resolved;
    }
    expect(
      wrong,
      isEmpty,
      reason: 'keys whose Arabic did not resolve: $wrong',
    );
  });

  test('a key whose Arabic differs from its English never resolves to English',
      () {
    var compared = 0;
    final fellBack = <String>[];
    for (final key in ar.keys) {
      final english = en[key];
      if (english == null) continue;
      // Entries that are deliberately identical in both languages (MCP, URL,
      // brand names) carry no signal here; presence is what covers them, in
      // the test above. Asserting inequality on those would be a false alarm.
      if (ar[key] == english) continue;
      compared++;
      if (ToolStrings('ar').t(key) == english) fellBack.add(key);
    }
    // The comparison must have run: a skip that skips everything is a pass
    // that proves nothing.
    expect(compared, greaterThan(150), reason: 'only $compared keys compared');
    expect(fellBack, isEmpty, reason: 'keys that fell back to English: $fellBack');
  });

  test('English still resolves to English', () {
    final wrong = <String, String>{};
    for (final key in en.keys) {
      final resolved = ToolStrings('en').t(key);
      if (resolved != en[key]) wrong[key] = resolved;
    }
    expect(wrong, isEmpty, reason: 'English keys that did not resolve: $wrong');
  });

  test('an unknown key resolves to itself rather than throwing', () {
    expect(const ToolStrings('ar').t('no-such-key-anywhere'), 'no-such-key-anywhere');
  });
}
