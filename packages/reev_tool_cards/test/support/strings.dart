import 'package:reev_tool_cards/reev_tool_cards.dart';

/// Strings for a test, with the language named by the caller.
///
/// No default. A helper that quietly supplies English is the same defect the
/// catalog guard exists to catch, one level up: the suite would never render a
/// card in Arabic and could not notice the default coming back.
ToolStrings stringsFor(String language) {
  assert(language == 'en' || language == 'ar',
      'name the language: en or ar, not "$language"');
  return ToolStrings(language);
}
