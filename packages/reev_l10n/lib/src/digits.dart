import 'package:intl/intl.dart';

/// Digit policy: Western digits (0-9) by default, also in Arabic (matches the
/// catalog). A user setting can switch to Eastern Arabic-Indic digits.
///
/// Audit finding (intl): locale `ar` formats with Western digits, but `ar_EG`
/// (what an Egyptian device reports) formats with Eastern digits. So never pass
/// the device locale straight to NumberFormat/DateFormat; go through the helpers
/// below, which format with a neutral pattern and then apply the digit setting.
enum DigitStyle { western, eastern }

const _east = '٠١٢٣٤٥٦٧٨٩';

/// Converts digits and separators of an already formatted string.
String applyDigits(String s, DigitStyle style) {
  if (style == DigitStyle.western) return s;
  final b = StringBuffer();
  for (final r in s.runes) {
    final c = String.fromCharCode(r);
    if (r >= 0x30 && r <= 0x39) {
      b.write(_east[r - 0x30]);
    } else if (c == ',') {
      b.write('٬');
    } else if (c == '.') {
      b.write('٫');
    } else {
      b.write(c);
    }
  }
  return b.toString();
}

final NumberFormat reevNumberFormat = NumberFormat.decimalPattern('en');

/// Counts, tokens, costs. Pass the result as a String placeholder when a
/// message needs grouping separators; int placeholders stay Western.
String formatCount(num n, {DigitStyle digits = DigitStyle.western}) => applyDigits(reevNumberFormat.format(n), digits);

String _lang(String locale) => locale.split(RegExp('[_-]')).first;

/// Medium date, e.g. "2 ديسمبر 2026". Needs `initializeDateFormatting(lang)`
/// (gen-l10n delegates do this for the app locale).
String formatDate(DateTime d, {String locale = 'en', DigitStyle digits = DigitStyle.western}) =>
    applyDigits(DateFormat.yMMMd(_lang(locale)).format(d), digits);

/// 24h clock, e.g. "13:05".
String formatTime(DateTime d, {String locale = 'en', DigitStyle digits = DigitStyle.western}) =>
    applyDigits(DateFormat.Hm(_lang(locale)).format(d), digits);
