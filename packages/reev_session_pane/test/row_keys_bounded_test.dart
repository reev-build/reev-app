// The timeline hands every laid-out row a GlobalKey and used to keep it for the
// life of the widget. These pin what bounds that map now and what a key's
// removal does.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

List<ConversationRow> _rows(int from, int to) => [
      for (var i = from; i < to; i++)
        i.isEven
            ? AssistantTextRow('r$i', markdown: 'Answer number $i')
            : UserInputRow('r$i', text: 'Question number $i'),
    ];

Widget _app(List<ConversationRow> rows) => MaterialApp(
      theme: ReevTheme.zaiLight(),
      locale: const Locale('en'),
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      home: Scaffold(body: TimelineView(rows: rows)),
    );

int _keys(WidgetTester t) =>
    (t.state(find.byType(TimelineView)) as dynamic).debugRowKeyCount as int;

void main() {
  testWidgets('keys for rows that left the list are dropped', (t) async {
    t.view.physicalSize = const Size(412 * 2.75, 915 * 2.75);
    t.view.devicePixelRatio = 2.75;
    addTearDown(t.view.reset);
    await t.pumpWidget(_app(_rows(0, 60)));
    await t.pump(const Duration(milliseconds: 300));
    final before = _keys(t);
    expect(before, greaterThan(0));

    // A completely different list of the same size: none of the first list's
    // rows are in it. Without pruning the map would hold both lists' keys.
    await t.pumpWidget(_app(_rows(100, 160)));
    await t.pump(const Duration(milliseconds: 300));
    expect(_keys(t), lessThanOrEqualTo(before),
        reason: 'keys of rows that left the list must not accumulate');
  });

  testWidgets('a row that stays keeps its key and stays mounted', (t) async {
    t.view.physicalSize = const Size(412 * 2.75, 915 * 2.75);
    t.view.devicePixelRatio = 2.75;
    addTearDown(t.view.reset);
    await t.pumpWidget(_app(_rows(0, 20)));
    await t.pump(const Duration(milliseconds: 300));
    final newest = find.byKey(const ValueKey<String>('r19'));
    expect(newest, findsOneWidget);
    final element = t.element(newest);

    await t.pumpWidget(_app(_rows(0, 21)));
    await t.pump(const Duration(milliseconds: 300));
    expect(t.element(find.byKey(const ValueKey<String>('r19'))), same(element),
        reason: 'pruning must not rebuild a row that is still in the list');
  });

  testWidgets('an unchanged list prunes nothing', (t) async {
    t.view.physicalSize = const Size(412 * 2.75, 915 * 2.75);
    t.view.devicePixelRatio = 2.75;
    addTearDown(t.view.reset);
    final rows = _rows(0, 30);
    await t.pumpWidget(_app(rows));
    await t.pump(const Duration(milliseconds: 300));
    final n = _keys(t);
    await t.pumpWidget(_app(rows));
    await t.pump(const Duration(milliseconds: 300));
    expect(_keys(t), n);
  });
}
