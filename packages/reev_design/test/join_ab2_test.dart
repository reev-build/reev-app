import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

void main() {
  testWidgets('ab2 joining with caret-test conditions', (t) async {
    const text = 'أصلح ملف src/app.ts الآن';
    t.view.physicalSize = const Size(780, 140 * 4);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    TextEditingController mk([TextSelection? sel]) {
      final c = TextEditingController(text: text);
      if (sel != null) c.selection = sel;
      return c;
    }
    await t.pumpWidget(
      MaterialApp(
        theme: ReevTheme.zaiDark(),
        home: Directionality(
          textDirection: TextDirection.rtl,
          child: Scaffold(
            body: Column(
              children: [
                ReevTextField(
                  controller: mk(),
                  autofocus: true,
                  cursorOpacityAnimates: false,
                ),
                ReevTextField(
                  controller: mk(const TextSelection.collapsed(offset: 19)),
                  autofocus: true,
                  cursorOpacityAnimates: false,
                ),
                ReevTextField(
                  controller: mk(
                    const TextSelection(baseOffset: 9, extentOffset: 19),
                  ),
                  autofocus: true,
                  cursorOpacityAnimates: false,
                  maxLines: 2,
                ),
              ],
            ),
          ),
        ),
      ),
    );
    await t.pump(const Duration(milliseconds: 300));
    await expectLater(
      find.byType(Scaffold),
      matchesGoldenFile('goldens/ab2_joining.png'),
    );
  });
}
