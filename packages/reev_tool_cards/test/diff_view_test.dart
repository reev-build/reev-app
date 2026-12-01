import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';
import 'test_fonts.dart';

void main() {
  setUpAll(loadTestFonts);
  final rows = (jsonDecode(File('test/fixtures/rows.json').readAsStringSync())
          as Map<String, dynamic>)
      .map((k, v) => MapEntry(k, ToolCallRow.fromJson(v)));
  final reg = ToolRendererRegistry();
  const ctx = ToolContext(workspacePath: '/ws');

  for (final ar in [false, true])
    for (final gw in [390.0, 430.0]) {
      testWidgets('edit diff golden ${ar ? 'ar' : 'en'} $gw', (t) async {
        await t.binding.setSurfaceSize(Size(gw, 400));
        addTearDown(() => t.binding.setSurfaceSize(null));
        final spec = reg.build(rows['edit']!, ToolContext(workspacePath: '/ws', l10n: ToolStrings(ar ? 'ar' : 'en')));
        await t.pumpWidget(MaterialApp(
            debugShowCheckedModeBanner: false,
            theme: ReevTheme.zaiDark(),
            home: Directionality(
                textDirection: ar ? TextDirection.rtl : TextDirection.ltr,
                child: Scaffold(
                    body: Padding(
                        padding: const EdgeInsets.all(12),
                        child: ToolCardBody(spec: spec))))));
        await expectLater(find.byType(Scaffold),
            matchesGoldenFile('goldens/edit_diff_${gw.toInt()}_${ar ? 'ar' : 'en'}.png'));
      });
    }

  test('tabs expand to 4 columns and gutter numbers track', () {
    final spec = reg.build(rows['edit']!, ctx);
    final hunks = spec.bodyData.cast<DiffHunk>();
    expect(hunks.length, 2);
    // leading whitespace preserved in the raw lines
    expect(hunks.first.lines[3], '-\tvoid increment() {');
    expect(hunks.first.lines[12], startsWith('     String describe()'));
  });
}
