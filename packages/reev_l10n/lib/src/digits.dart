import 'package:intl/intl.dart';

/// Digit policy: Western digits (0-9) everywhere, also in Arabic, for tokens,
/// costs, versions and counts. Always format through these, never via
/// `NumberFormat(null, 'ar')` which can switch to Arabic-Indic digits.
final NumberFormat reevNumberFormat = NumberFormat.decimalPattern('en');
String formatCount(num n) => reevNumberFormat.format(n);
