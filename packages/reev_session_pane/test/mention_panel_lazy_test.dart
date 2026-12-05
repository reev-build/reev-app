import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

List<PromptSuggestionSection> sections(int n) => [
      PromptSuggestionSection(
        id: 'files',
        title: 'Files',
        options: [
          for (var i = 0; i < n; i++)
            PromptSuggestionOption(
              id: 'opt-$i',
              label: 'lib/src/file_$i.dart',
              description: 'option number $i',
            ),
        ],
      ),
    ];

/// Option rows the panel actually constructed. Every option row carries a
/// `suggestion-option-<id>` key, and only constructed widgets appear in the
/// tree, so this is the number of rows built.
/// Rows constructed since the last reset: the panel counts every row builder
/// it invokes, so this is construction cost, not just what is mounted.
int builtRows() => PromptSuggestionPanel.builtRows;

Widget host(List<PromptSuggestionSection> s) => MaterialApp(
      theme: ReevTheme.zaiLight(),
      home: Scaffold(
        body: Align(
          alignment: Alignment.bottomCenter,
          child: PromptSuggestionPanel(
            title: 'Mentions',
            trigger: '@',
            sections: s,
            selectedIndex: 0,
            hasActiveQuery: true,
            onSelect: (_) {},
            description: 'search files',
          ),
        ),
      ),
    );

void main() {
  testWidgets('a 500-option panel builds only the rows it lays out',
      (t) async {
    t.view.physicalSize = const Size(390, 800);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);

    PromptSuggestionPanel.builtRows = 0;
    await t.pumpWidget(host(sections(500)));
    await t.pumpAndSettle();

    final built = builtRows();
    // ignore: avoid_print
    print('MENTION options=500 built=$built');
    expect(built, greaterThan(0), reason: 'the visible rows are built');
    expect(built, lessThan(60),
        reason: 'a 273pt panel does not build all 500 option rows');
    expect(t.takeException(), isNull);
  });

  testWidgets('the last option is reachable by scrolling', (t) async {
    t.view.physicalSize = const Size(390, 800);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);

    PromptSuggestionPanel.builtRows = 0;
    await t.pumpWidget(host(sections(500)));
    await t.pumpAndSettle();
    final before = builtRows();

    await t.drag(find.byType(PromptSuggestionPanel), const Offset(0, -600));
    await t.pumpAndSettle();
    // ignore: avoid_print
    print('MENTION after scroll built=${builtRows()} (was $before)');
    expect(builtRows(), greaterThan(before), reason: 'scrolling builds more rows');
    expect(builtRows(), lessThan(200),
        reason: 'still lazy after scrolling');
  });

  testWidgets('a short list still renders every row', (t) async {
    t.view.physicalSize = const Size(390, 800);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);

    PromptSuggestionPanel.builtRows = 0;
    await t.pumpWidget(host(sections(6)));
    await t.pumpAndSettle();
    // ignore: avoid_print
    print('MENTION short options=6 built=${builtRows()}');
    expect(builtRows(), 6);
    expect(t.takeException(), isNull);
  });
}
