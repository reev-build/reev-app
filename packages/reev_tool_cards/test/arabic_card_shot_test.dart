// The Arabic transcript card at phone size, RTL: the proof that the exit-code
// line, the "show more" button and the copy tooltip are ours and Arabic.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';

import 'test_fonts.dart';

Widget app(Widget child) => MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ReevTheme.zaiDark(),
      locale: const Locale('ar'),
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: const [
        ...ReevL10n.localizationsDelegates,
        ...GlobalMaterialLocalizations.delegates,
      ],
      home: Directionality(
        textDirection: TextDirection.rtl,
        child: Scaffold(
          body: Padding(
            padding: const EdgeInsets.all(12),
            child: SizedBox(width: 366, child: SingleChildScrollView(child: child)),
          ),
        ),
      ),
    );

void main() {
  setUpAll(loadTestFonts);

  testWidgets('arabic bash card 390x844', (t) async {
    t.view.physicalSize = const Size(390, 844);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    const ar = ToolStrings('ar');
    final r = ToolCallRow.fromJson(<String, Object?>{
      'toolCallId': 'b1',
      'toolName': 'Bash',
      'status': 'success',
      'input': {'command': 'pnpm build'},
      'output': {
        'text': List.generate(80, (i) => 'error TS$i: cannot build').join('\n'),
        'display': {
          'kind': 'bash',
          'stdout': List.generate(80, (i) => 'error TS$i: cannot build').join('\n'),
          'exitCode': 1,
        },
      },
    });
    await t.pumpWidget(app(ToolCard(
        id: r.toolCallId,
        spec: ToolRendererRegistry()
            .build(r, const ToolContext(workspacePath: '/ws', l10n: ar)),
        l10n: ar)));
    await t.pump();
    await t.tap(find.byType(ToolCard));
    await t.pump();
    await t.pump(const Duration(milliseconds: 300));
    expect(t.takeException(), isNull);
    await expectLater(
      find.byType(MaterialApp),
      matchesGoldenFile('shots/arabic_bash_card_390x844.png'),
    );
  });
}
