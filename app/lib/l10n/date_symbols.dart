import 'package:intl/date_symbol_data_local.dart' show initializeDateFormatting;

/// Loads intl's date and time symbols. Nothing else in the app does, and
/// without it every documented date helper throws instead of formatting.
///
/// `DateFormat` raises `LocaleDataException` for a locale whose symbols were
/// never loaded, so `formatDate`, `formatTime` and `formatTime12` in reev_l10n
/// are landmines until this has run: they are documented as usable in Arabic and
/// would throw on the first call. main() awaits this before the first frame, so
/// no screen can be the one that formats first.
///
/// One call covers every locale the app offers (ar and en): the bundled loader
/// in intl 0.20.3 takes a locale argument and ignores it, building the whole
/// symbol map on the first call and returning at once on later ones. A
/// per-locale loop would be a comment pretending to be a saving. The whole table
/// measures ~50us in AOT and is linked into the binary whichever locales are
/// asked for, so filtering would save nothing; the per-locale API that exists,
/// `initializeDateFormattingCustom`, replaces the table rather than adding to
/// it and so cannot hold ar and en at once.
Future<void> initDateSymbols() => initializeDateFormatting();
