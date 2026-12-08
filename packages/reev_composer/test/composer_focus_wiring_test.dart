import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'view_test.dart' as vt;

/// The view watches the field's FocusNode and hands it to the card (report row
/// 44). `_focused` existed and was never read, so nothing on screen said the
/// composer had focus; the reference moves the card's border with
/// `focus-within` (ChatPromptEditor.tsx:424 @82a618d4).
void main() {
  testWidgets('focusing the field moves the card hairline', (t) async {
    final h = vt.H();
    await h.mount(t);
    final colors = ReevTheme.zaiDark().extension<ReevColors>()!;

    expect(t.widget<ReevFakeGlass>(find.byType(ReevFakeGlass)).borderColor,
        isNull);
    await t.tap(find.byType(TextField));
    await t.pump();
    expect(t.widget<ReevFakeGlass>(find.byType(ReevFakeGlass)).borderColor,
        colors.inputBorderFocused);
  });
}
