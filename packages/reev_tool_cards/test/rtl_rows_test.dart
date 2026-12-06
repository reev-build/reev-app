import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';
import 'test_fonts.dart';

ToolCallRow r(String id, String tool, String status, Map<String, Object?> input) =>
    ToolCallRow.fromJson(
        {'toolCallId': id, 'toolName': tool, 'status': status, 'input': input});

void main() {
  setUpAll(loadTestFonts);
  final reg = ToolRendererRegistry();
  for (final ar in [false, true]) {
    for (final w in [320.0, 390.0]) {
      testWidgets('detailed rows ${ar ? 'ar' : 'en'} $w at 2.0x text scale: no overflow',
          (t) async {
        await t.binding.setSurfaceSize(Size(w, 360));
        addTearDown(() => t.binding.setSurfaceSize(null));
        final ctx = ToolContext(workspacePath: '/ws', l10n: ToolStrings(ar ? 'ar' : 'en'));
        await t.pumpWidget(MaterialApp(
            debugShowCheckedModeBanner: false,
            theme: ReevTheme.zaiDark(),
            builder: (c, child) => MediaQuery(
                data: MediaQuery.of(c).copyWith(textScaler: const TextScaler.linear(2.0)),
                child: child!),
            home: Directionality(
                textDirection: ar ? TextDirection.rtl : TextDirection.ltr,
                child: Scaffold(
                    body: ToolRowList(nameOnly: false, rows: [
                  r('1', 'Read', 'success', {'file_path': '/ws/src/app.ts'}),
                  r('2', 'Bash', 'success', {'command': 'flutter test --update-goldens'}),
                  r('3', 'Edit', 'success',
                      {'file_path': '/ws/lib/a.dart', 'old_string': 'a', 'new_string': 'b'}),
                ], registry: reg, ctx: ctx)))));
        await t.pump(const Duration(milliseconds: 100));
        expect(t.takeException(), isNull);
        await expectLater(find.byType(Scaffold),
            matchesGoldenFile('goldens/rtl_detailed_${w.toInt()}_${ar ? 'ar' : 'en'}.png'));
      });
    }
  }
}
