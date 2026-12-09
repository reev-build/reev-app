import 'package:flutter_test/flutter_test.dart';
import 'package:reev_session_pane/src/screens/screen_strings.dart';

/// The session pane's strings now come from the catalog.
///
/// These assert the rendered text, not the plumbing: the map this replaced held
/// Arabic that no ARB carried, and the values had to arrive on screen unchanged
/// apart from tomorrow, which adopts the catalog's spelling so one word has one
/// spelling in the product.
void main() {
  final ar = ScreenStrings('ar');
  final en = ScreenStrings('en');

  test('the Arabic that moved keeps its exact characters', () {
    expect(ar.t('inboxUnread', {'n': 3}), '3 غير مقروء');
    expect(ar.t('everyN', {'n': 5}), 'كل 5 دقيقة');
    expect(ar.t('budgetOf', {'spent': '4', 'limit': '10'}), '4 من 10');
    expect(ar.t('filesSelected', {'n': 2, 'total': 7}),
        'تم تحديد 2 من 7 ملفات');
    expect(ar.t('missedHint', {'n': 2}),
        'فاتت 2 تشغيلات بينما كان الجهاز مغلقا');
    expect(ar.t('fromAuto', {'name': 'Nightly'}), 'من Nightly');
    expect(ar.t('deleteAutoBody'),
        'سيؤدي هذا إلى إزالة الأتمتة وسجل تشغيلها.');
    expect(ar.t('cronInvalid'), 'استخدم 5 حقول، مثل \u20680 9 * * 1-5\u2069');
  });

  test('share keeps its FSI/PDI isolates through the catalog', () {
    final s = ar.t('share', {'pct': '42'});
    expect(s, '\u206842%\u2069 من التكلفة');
    expect(s.startsWith('\u2068'), isTrue);
    expect(s.contains('\u2069'), isTrue);
    expect(en.t('share', {'pct': '42'}), '42% of cost');
  });

  test('everyOne and everyTwo are whole sentences, not plurals', () {
    expect(ar.t('everyOne'), 'كل دقيقة');
    expect(ar.t('everyTwo'), 'كل دقيقتين');
    expect(ar.t('everyOne').contains('{'), isFalse);
    expect(ar.t('everyTwo').contains('{'), isFalse);
  });

  test('tomorrow takes the catalog spelling, one word one spelling', () {
    expect(ar.t('tomorrow'), 'غدًا');
    expect(en.t('tomorrow'), 'Tomorrow');
  });

  test('the English side is unchanged', () {
    expect(en.t('rewindTitle'), 'Rewind');
    expect(en.t('subSummary', {'running': 1, 'done': 2, 'failed': 0}),
        '1 running, 2 done, 0 failed');
    expect(en.t('everyOne'), 'Every 1 min');
  });

  test('an unknown key still comes back as the key', () {
    expect(ar.t('noSuchKey'), 'noSuchKey');
  });
}
