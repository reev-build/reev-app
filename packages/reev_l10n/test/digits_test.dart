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
}
