# Number/date formatting audit (Arabic)
- intl `ar` -> Western digits; `ar_EG` (Egyptian device locale) -> Eastern digits (١٢٬٣٤٥, ٢ ديسمبر ٢٠٢٦). Passing the device locale to NumberFormat/DateFormat flips digits silently.
- Catalog policy stays Western digits; ARB int placeholders are unformatted (no "format"), so they stay Western. Only 1 "format" use in the catalog (a String placeholder, not numeric).
- `reev_l10n/lib/src/digits.dart`: DigitStyle {western, eastern}, applyDigits, formatCount, formatDate, formatTime. Default western; a settings toggle passes eastern. Tested in test/digits_test.dart (ar, ar_EG, eastern, en).
- Not wired: no settings toggle exists yet; shell must expose DigitStyle and pass it to the helpers. Messages with int placeholders (e.g. "{count}m ago") stay Western regardless of the setting until they take a pre-formatted String placeholder.
