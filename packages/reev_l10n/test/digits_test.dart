import 'package:flutter_test/flutter_test.dart';
import 'package:intl/date_symbol_data_local.dart';
import 'package:reev_l10n/src/digits.dart';

void main() {
  setUpAll(() async {
    await initializeDateFormatting('ar');
    await initializeDateFormatting('en');
  });
  test('counts: Western by default, Eastern on setting', () {
    expect(formatCount(12345.6), '12,345.6');
    expect(formatCount(12345, digits: DigitStyle.eastern), '١٢٬٣٤٥');
    expect(formatCount(1.5, digits: DigitStyle.eastern), '١٫٥');
  });
  test('ar_EG device locale still yields Western digits by default', () {
    expect(formatDate(DateTime(2026, 12, 2), locale: 'ar_EG'), '2 ديسمبر 2026');
    expect(formatTime(DateTime(2026, 12, 2, 13, 5), locale: 'ar_EG'), '13:05');
  });
  test('eastern setting applies to dates and times', () {
    expect(formatDate(DateTime(2026, 12, 2), locale: 'ar', digits: DigitStyle.eastern), '٢ ديسمبر ٢٠٢٦');
    expect(formatTime(DateTime(2026, 12, 2, 13, 5), locale: 'ar', digits: DigitStyle.eastern), '١٣:٠٥');
  });
  test('en date unaffected', () {
    expect(formatDate(DateTime(2026, 12, 2)), 'Dec 2, 2026');
  });
  test('western is enforced, not assumed: Eastern input comes back Western', () {
    // DateFormat on locale ar already emits Eastern digits, so a one-way
    // converter used to leave "٢ ديسمبر ٢٠٢٦" in place under a Western policy.
    expect(applyDigits('١٢٣٬٤٥٦٫٧', DigitStyle.western), '123,456.7');
    expect(applyDigits('۱۲۳', DigitStyle.western), '123');
    expect(formatDate(DateTime(2026, 12, 2), locale: 'ar'), '2 ديسمبر 2026');
    expect(formatTime(DateTime(2026, 12, 2, 17, 5), locale: 'ar'), '17:05');
  });
  test('12h form carries the locale day-period marker', () {
    // intl separates the time from the marker with U+202F; normalize the
    // separator so the assertion is about the marker, not the space flavour.
    String n(String s) =>
        s.replaceAll('\u202f', ' ').replaceAll('\u00a0', ' ');
    expect(n(formatTime12(DateTime(2026, 12, 2, 17, 5), locale: 'en')), '5:05 PM');
    expect(n(formatTime12(DateTime(2026, 12, 2, 17, 5), locale: 'ar')), '5:05 م');
    expect(n(formatTime12(DateTime(2026, 12, 2, 17, 5), locale: 'ar', digits: DigitStyle.eastern)), '٥:٠٥ م');
  });
  test('an uninitialized locale degrades to 24h instead of throwing', () {
    // No initializeDateFormatting for 'zz': the formatter must not take the
    // caller down, it must return the neutral shape.
    expect(formatTime12(DateTime(2026, 12, 2, 17, 5), locale: 'zz'), '17:05');
  });
}
