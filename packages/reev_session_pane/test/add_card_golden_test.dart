import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:material_ui/material_ui.dart' show GlobalMaterialLocalizations;
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/src/logic/mention_types.dart';
import 'package:reev_session_pane/src/widgets/add_card.dart';

/// Whole-screen goldens for the ADD card, 360x800 logical, matching the
/// 382x850 reference recording at dpr 1.0625. The card is bottom-anchored
/// (bottomOffset 134.8pt) over a manual 55% scrim and a placeholder
/// backdrop. Plugin/session names below are FIXTURE values copied from the
/// recording for visual comparison; the shipped widget renders whatever
/// catalog it is given.

MentionItem plugin(String id, String label, String desc,
        {bool disabled = false}) =>
    MentionItem(
      id: id,
      category: MentionCategory.plugins,
      label: label,
      description: desc,
      value: label,
      markdown: '@$label',
      disabled: disabled,
      disabledReason: disabled ? desc : null,
    );

final fixturePlugins = [
  plugin('visualize', 'Visualize', 'Create interactive explanations, charts a…'),
  plugin('node-repl', 'Node Repl Host', 'Shared node_repl runtime host …'),
  plugin('browser-use', 'Browser Use', 'Name conflicts with another enable…',
      disabled: true),
  plugin('documents', 'Documents', 'DOCX document production skills an…'),
  plugin('pdf', 'PDF', 'PDF production skills and a PDF viewer panel, p…'),
  plugin('presentations', 'Presentations', 'PPTX presentation production skil…'),
  plugin('spreadsheets', 'Spreadsheets', 'XLSX spreadsheet production skill…'),
  plugin('office-tools', 'Office Tools', 'Advanced Office creation tools — Wo…'),
];

final fixtureSessions = [
  const MentionItem(
    id: 's1',
    category: MentionCategory.sessions,
    label: 'ازيك عامل اب …',
    description: 'draft:0b43f9ad-e9d9-4384-a91b-9657f598…',
    value: 's1',
    markdown: '#s1',
  ),
];

Widget scene({required bool loading, bool filled = false}) {
  const sz = Size(360, 800);
  return RepaintBoundary(
    key: const Key('shot'),
    child: MaterialApp(
      debugShowCheckedModeBanner: false,
      locale: const Locale('en'),
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      theme: ReevTheme.zaiDark(),
      home: MediaQuery(
        data: const MediaQueryData(size: sz),
        child: Scaffold(
          backgroundColor: const Color(0xFF000000),
          body: Stack(children: [
            Positioned.fill(
              child: Padding(
                padding: const EdgeInsets.fromLTRB(11, 110, 11, 0),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    for (final w in [250.0, 300.0, 210.0, 320.0, 180.0])
                      Padding(
                        padding: const EdgeInsets.only(bottom: 28),
                        child: Container(
                            height: 13,
                            width: w,
                            decoration: BoxDecoration(
                                color: const Color(0xFF9A9A9A),
                                borderRadius: BorderRadius.circular(3))),
                      ),
                  ],
                ),
              ),
            ),
            const Positioned.fill(
                child: ColoredBox(color: Color(0x8C000000))),
            Positioned(
              left: 7.5,
              right: 7.5,
              bottom: AddCard.bottomOffset,
              child: AddCard(
                plugins: filled ? fixturePlugins : const [],
                sessions: loading ? fixtureSessions : const [],
                pluginsLoading: loading,
              ),
            ),
          ]),
        ),
      ),
    ),
  );
}

void main() {
  Future<void> shot(WidgetTester t, Widget scene_, String name) async {
    const sz = Size(360, 800);
    t.view.physicalSize = Size(sz.width * 1.0625, sz.height * 1.0625);
    t.view.devicePixelRatio = 1.0625;
    addTearDown(t.view.reset);
    await t.pumpWidget(scene_);
    await t.pump();
    await t.pump(const Duration(milliseconds: 300));
    await expectLater(find.byKey(const Key('shot')),
        matchesGoldenFile('goldens/${name}_360x800.png'));
  }

  testWidgets('add card searching', (t) async {
    await shot(t, scene(loading: true), 'add_card_searching_dark');
  });

  testWidgets('add card filled', (t) async {
    await shot(t, scene(loading: false, filled: true), 'add_card_filled_dark');
  });

  testWidgets('opens over scrim and reports taps', (t) async {
    const sz = Size(360, 800);
    t.view.physicalSize = sz;
    t.view.devicePixelRatio = 1.0;
    addTearDown(t.view.reset);
    MentionItem? picked;
    var attached = false;
    await t.pumpWidget(MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ReevTheme.zaiDark(),
      home: MediaQuery(
        data: const MediaQueryData(size: sz),
        child: Scaffold(
          body: Builder(
            builder: (c) => Center(
              child: ElevatedButton(
                key: const Key('open-add'),
                onPressed: () => AddCard.show(c,
                    plugins: fixturePlugins,
                    sessions: fixtureSessions,
                    onAttachments: () => attached = true,
                    onPlugin: (m) => picked = m),
                child: const Text('open'),
              ),
            ),
          ),
        ),
      ),
    ));
    await t.tap(find.byKey(const Key('open-add')));
    await t.pumpAndSettle();
    expect(
        find.byWidgetPredicate((w) =>
            w is ModalBarrier &&
            w.color == const Color(0x8C000000) &&
            w.dismissible),
        findsOneWidget);
    // Disabled row does not fire.
    await t.tap(find.byKey(const Key('add-plugin-browser-use')));
    await t.pumpAndSettle();
    expect(picked, isNull);
    // Enabled row fires and dismisses.
    await t.tap(find.byKey(const Key('add-plugin-pdf')));
    await t.pumpAndSettle();
    expect(picked?.id, 'pdf');
    expect(find.byKey(const Key('add-plugin-pdf')), findsNothing);
    expect(attached, isFalse); // attachments row not tapped in this flow
  });
}
