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
const _west = '0123456789';

/// Converts digits and separators of an already formatted string, in BOTH
/// directions. Western is the default and it has to be enforced, not assumed:
/// DateFormat on locale `ar` already emits Eastern digits, so a one-way
/// converter left "٢ ديسمبر ٢٠٢٦" in place under a policy that says Western.
String applyDigits(String s, DigitStyle style) {
  final b = StringBuffer();
  for (final r in s.runes) {
    if (style == DigitStyle.eastern) {
      if (r >= 0x30 && r <= 0x39) {
        b.write(_east[r - 0x30]);
      } else if (r == 0x2C) {
        b.write('٬');
      } else if (r == 0x2E) {
        b.write('٫');
      } else {
        b.writeCharCode(r);
      }
    } else {
      // Arabic-Indic (U+0660..) and Extended Arabic-Indic (U+06F0.., Persian and
      // Urdu) both come back to ASCII, with their separators.
      if (r >= 0x0660 && r <= 0x0669) {
        b.write(_west[r - 0x0660]);
      } else if (r >= 0x06F0 && r <= 0x06F9) {
        b.write(_west[r - 0x06F0]);
      } else if (r == 0x066C) {
        b.write(',');
      } else if (r == 0x066B) {
        b.write('.');
      } else {
        b.writeCharCode(r);
      }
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

/// Localized 12-hour clock with the locale's own day-period marker, e.g.
/// "5:30 ص" / "5:30 PM". This is the form for anything the user reads as a
/// time; the 24h [formatTime] below is for log lines, where a fixed shape
/// matters more than reading naturally.
String formatTime12(DateTime d, {String locale = 'en', DigitStyle digits = DigitStyle.western}) {
  try {
    return applyDigits(DateFormat.jm(_lang(locale)).format(d), digits);
  } catch (_) {
    // Nothing in this app calls initializeDateFormatting today, and a locale
    // without loaded date symbols throws here. A tool card must not take the
    // row down with it, so the fallback is the 24h shape - visibly unlocalized
    // rather than a crash. Fix the initialization and this branch stops firing.
    return applyDigits(DateFormat.Hm().format(d), digits);
  }
}

/// 24h clock, e.g. "13:05". Log lines only.
String formatTime(DateTime d, {String locale = 'en', DigitStyle digits = DigitStyle.western}) =>
    applyDigits(DateFormat.Hm(_lang(locale)).format(d), digits);
