import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';
import 'test_fonts.dart';

void main() {
  setUpAll(loadTestFonts);
  const ctx = ToolContext();
  final reg = ToolRendererRegistry();
  final rows = [
    for (var i = 0; i < 60; i++)
      ToolCallRow(
          toolCallId: 'r$i',
          toolName: 'Bash',
          status: ToolRowStatus.success,
          input: {'command': 'echo $i'},
          outputText: 'x'),
  ];

  Widget page(Widget body, {ThemeData? theme}) => MaterialApp(
      theme: theme ?? ReevTheme.zaiLight(), home: Scaffold(body: body));

  testWidgets('cards use NO BackdropFilter (perf budget): 60 cards, 0 blurs',
      (t) async {
    await t.pumpWidget(page(SingleChildScrollView(
        child: ToolRowList(
            rows: rows,
            registry: reg,
            ctx: ctx,
            settings: const GroupSettings(execute: false)))));
    expect(find.byType(BackdropFilter), findsNothing);
    expect(find.byType(ToolCard), findsNWidgets(60));
  });

  testWidgets('screen with header + 60 cards has exactly one BackdropFilter',
      (t) async {
    await t.pumpWidget(page(Stack(children: [
      SingleChildScrollView(
          child: ToolRowList(
              rows: rows,
              registry: reg,
              ctx: ctx,
              settings: const GroupSettings(execute: false))),
      const ReevGlassHeader(title: Text('Session')),
    ])));
    expect(find.byType(BackdropFilter), findsOneWidget);
  });

  testWidgets('card colours come from ReevColors (dark vs light differ)',
      (t) async {
    late ToolCardColors l, d;
    await t.pumpWidget(page(Builder(builder: (c) {
      l = ToolCardTheme.of(c);
      return const SizedBox();
    })));
    await t.pumpWidget(page(Builder(builder: (c) {
      d = ToolCardTheme.of(c);
      return const SizedBox();
    }), theme: ReevTheme.zaiDark()));
    await t.pumpAndSettle();
    expect(l.subtle == d.subtle && l.codeBg == d.codeBg && l.diffAdd == d.diffAdd, isFalse);
    expect(l.success, isNot(d.success));
  });

  Widget scene(TextDirection d, String lang, String title, bool dark) =>
      RepaintBoundary(
        key: const ValueKey('h'),
        child: MaterialApp(
          debugShowCheckedModeBanner: false,
          theme: goldenTheme(dark: dark),
          home: Directionality(
            textDirection: d,
            child: Scaffold(
              body: Builder(
                  builder: (c) => Stack(children: [
                        ListView(
                            padding: EdgeInsets.only(top: c.glass.headerSpace),
                            children: [
                              Container(
                                  height: 90,
                                  margin: const EdgeInsets.all(10),
                                  decoration: BoxDecoration(
                                      gradient: const LinearGradient(
                                          colors: [Colors.orange, Colors.pink]),
                                      borderRadius: BorderRadius.circular(16))),
                              ToolRowList(
                                  rows: goldenRows(),
                                  registry: reg,
                                  ctx: ToolContext(
                                      workspacePath: '/ws',
                                      l10n: ToolStrings(lang)),
                                  settings:
                                      const GroupSettings(execute: false)),
                            ]),
                        ReevGlassHeader(
                            leading: const Icon(Icons.arrow_back),
                            title: Text(title),
                            trailing: const [Icon(Icons.more_vert)]),
                      ])),
            ),
          ),
        ),
      );

  Future<void> golden(WidgetTester t, Widget w, String name) async {
    for (final gw in [390.0, 412.0, 430.0]) {
      await t.binding.setSurfaceSize(Size(gw, 520));
      await t.pumpWidget(w);
      await t.pumpAndSettle();
      await expectLater(find.byKey(const ValueKey('h')),
          matchesGoldenFile('goldens/${name}_${gw.toInt()}.png'));
    }
  }

  testWidgets(
      'golden: LTR English header',
      (t) => golden(
          t,
          scene(TextDirection.ltr, 'en', 'REEV session: fix login bug', false),
          'glass_header_ltr_en'));
  testWidgets(
      'golden: RTL Arabic header',
      (t) => golden(
          t,
          scene(TextDirection.rtl, 'ar', 'جلسة REEV: إصلاح مشكلة تسجيل الدخول',
              false),
          'glass_header_rtl_ar'));
  testWidgets(
      'golden: dark LTR header',
      (t) => golden(t, scene(TextDirection.ltr, 'en', 'REEV session', true),
          'glass_header_dark_en'));
}

List<ToolCallRow> goldenRows() => [
      const ToolCallRow(
          toolCallId: 'g1',
          toolName: 'Bash',
          status: ToolRowStatus.success,
          input: {'command': 'flutter test', 'description': 'run tests'},
          outputText: '00:04 +44: All tests passed!'),
      ToolCallRow.fromJson({
        'toolCallId': 'g2',
        'toolName': 'Edit',
        'status': 'success',
        'input': {'file_path': '/ws/lib/login.dart'},
        'output': {
          'text': 'ok',
          'display': {
            'kind': 'file_diff',
            'filePath': '/ws/lib/login.dart',
            'additions': 2,
            'deletions': 1,
            'structuredPatch': [
              {
                'oldStart': 1,
                'newStart': 1,
                'lines': [' keep', '-old', '+new1', '+new2']
              }
            ]
          }
        }
      }),
      const ToolCallRow(
          toolCallId: 'g3',
          toolName: 'TodoWrite',
          status: ToolRowStatus.success,
          input: {
            'todos': [
              {'content': 'Fix the login bug', 'status': 'completed'},
              {'content': 'Write regression test', 'status': 'in_progress'}
            ]
          }),
      const ToolCallRow(
          toolCallId: 'g4',
          toolName: 'BrandNewTool',
          status: ToolRowStatus.error,
          input: {'a': 1},
          errorMessage: 'it broke'),
    ];
