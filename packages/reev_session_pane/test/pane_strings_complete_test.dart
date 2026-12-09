import 'package:flutter_test/flutter_test.dart';
import 'package:reev_session_pane/src/l10n/strings.dart';

/// PaneStrings holds its English and Arabic inline, in two maps written by
/// hand. A key that has one language and not the other renders blank on a
/// phone, and no golden in this package would notice, so this test holds the
/// two maps to the same key set with no empty values.
void main() {
  test('every PaneStrings key carries both languages', () {
    final en = PaneStrings.englishMap;
    final ar = PaneStrings.arabicMap;

    // A scan that stops seeing the maps must fail rather than pass empty.
    expect(en.length, greaterThan(500));
    expect(ar.length, greaterThan(500));

    final blankAr = <String>[];
    for (final entry in en.entries) {
      if (entry.value.trim().isEmpty) {
        blankAr.add('${entry.key} (empty English)');
        continue;
      }
      final a = ar[entry.key];
      if (a == null) {
        blankAr.add('${entry.key} (no Arabic)');
      } else if (a.trim().isEmpty) {
        blankAr.add('${entry.key} (empty Arabic)');
      }
    }
    final onlyAr = ar.keys.where((k) => !en.containsKey(k)).toList();

    expect(blankAr, isEmpty,
        reason: 'PaneStrings keys that render blank in Arabic:\n'
            '${blankAr.join('\n')}');
    expect(onlyAr, isEmpty,
        reason: 'PaneStrings keys with Arabic but no English:\n'
            '${onlyAr.join('\n')}');
  });
}
