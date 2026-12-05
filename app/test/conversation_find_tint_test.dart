// The tint that marks a find match. Pairing decides which row carries a mark
// (conversation_find_test.dart); this decides what the user sees on it, and in
// particular that the match being shown is stronger than the rest.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/sidebar/conversation_find.dart';

void main() {
  const brand = Color(0xFF00AA88);
  const marks = <String, List<(int, int)>>{
    'r6': [(2, 9)],
    'r9': [(0, 3)],
  };

  test('the match being shown is tinted stronger than the other marked rows', () {
    final active = findRowTint(marks: marks, activeRowId: 'r6', rowId: 'r6', brand: brand);
    final other = findRowTint(marks: marks, activeRowId: 'r6', rowId: 'r9', brand: brand);
    expect(active, brand.withValues(alpha: 0.16));
    expect(other, brand.withValues(alpha: 0.06));
  });

  test('the tint follows the active match when next moves it', () {
    final first = findRowTint(marks: marks, activeRowId: 'r9', rowId: 'r6', brand: brand);
    final second = findRowTint(marks: marks, activeRowId: 'r9', rowId: 'r9', brand: brand);
    expect(first, brand.withValues(alpha: 0.06));
    expect(second, brand.withValues(alpha: 0.16));
  });

  test('a row with no mark is not tinted, which is what an unpaired match leaves', () {
    expect(findRowTint(marks: marks, activeRowId: 'r6', rowId: 'r7', brand: brand), isNull);
  });

  test('when pairing marked nothing, nothing is tinted', () {
    expect(
      findRowTint(marks: const {}, activeRowId: null, rowId: 'r6', brand: brand),
      isNull,
    );
  });
}
