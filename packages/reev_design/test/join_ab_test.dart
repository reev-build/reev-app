import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

void main() {
  testWidgets('ab joining', (t) async {
    const text = 'أصلح ملف src/app.ts الآن';
    t.view.physicalSize = const Size(780, 480);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(
      MaterialApp(
        theme: ReevTheme.zaiDark(),
        home: Directionality(
          textDirection: TextDirection.rtl,
          child: Scaffold(
            body: Column(
              children: [
                const Text(text),
                TextField(controller: TextEditingController(text: text)),
                TextField(
                  controller: TextEditingController(text: text),
                  style: ReevTypography.fromUiFontSize(13).mobileInputSafe,
                ),
                ReevTextField(controller: TextEditingController(text: text)),
                ReevTextField(
                  controller: TextEditingController(text: text),
                  autofocus: true,
                  cursorOpacityAnimates: false,
                ),
                TextField(
                  controller: TextEditingController(text: text),
                  autofocus: true,
                ),
              ],
            ),
          ),
        ),
      ),
    );
    await t.pump();
    await expectLater(
      find.byType(Scaffold),
      matchesGoldenFile('goldens/ab_joining.png'),
    );
  });
}
