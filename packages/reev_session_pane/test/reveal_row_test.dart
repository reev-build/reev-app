// Find's reveal. A match is usually assistant text deep in a long
// conversation, outside the mounted window, so this asserts the two things
// that fail silently: the window never grows, or it grows and the scroll lands
// on a plausible neighbour instead of the match's row.
import 'package:flutter/foundation.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

const _physical = Size(412 * 2.75, 915 * 2.75);
const _dpr = 2.75;

List<ConversationRow> _rows(int n) => [
      for (var i = 0; i < n; i++)
        i.isEven
            ? AssistantTextRow('r$i', markdown: 'Answer number $i')
            : UserInputRow('r$i', text: 'Question number $i'),
    ];

Widget _app(List<ConversationRow> rows, ValueListenable<String?> reveal) => MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ReevTheme.zaiLight(),
      locale: const Locale('en'),
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      home: Scaffold(body: TimelineView(rows: rows, revealRow: reveal)),
    );

Finder _row(String id) => find.byKey(ValueKey<String>(id));

void main() {
  testWidgets('reveal grows the mounted window and lands on the match row', (t) async {
    t.view.physicalSize = _physical;
    t.view.devicePixelRatio = _dpr;
    addTearDown(t.view.reset);
    final reveal = ValueNotifier<String?>(null);
    addTearDown(reveal.dispose);
    await t.pumpWidget(_app(_rows(220), reveal));
    await t.pump(const Duration(milliseconds: 300));

    // An assistant row, and one older than the 150-row window: both are the
    // ordinary case for a find hit and neither is a rail item.
    expect(_row('r6'), findsNothing, reason: 'r6 is older than the mounted window');

    reveal.value = 'r6';
    await t.pump();
    for (var i = 0; i < 40 && _row('r6').evaluate().isEmpty; i++) {
      await t.pump(const Duration(milliseconds: 100));
    }
    expect(_row('r6'), findsOneWidget, reason: 'the window grew until the row existed');

    await t.pump(const Duration(milliseconds: 400));
    final rect = t.getRect(_row('r6'));
    final height = _physical.height / _dpr;
    expect(rect.top, greaterThanOrEqualTo(0.0), reason: 'the row is not above the viewport');
    expect(rect.bottom, lessThanOrEqualTo(height), reason: 'the row is not below the viewport');
    expect(rect.top, lessThan(height * 0.4),
        reason: 'the reveal put the row at the reading position, not somewhere plausible');
  });

  testWidgets('revealing a row already inside the window does not grow it', (t) async {
    t.view.physicalSize = _physical;
    t.view.devicePixelRatio = _dpr;
    addTearDown(t.view.reset);
    final reveal = ValueNotifier<String?>(null);
    addTearDown(reveal.dispose);
    await t.pumpWidget(_app(_rows(220), reveal));
    await t.pump(const Duration(milliseconds: 300));

    reveal.value = 'r210';
    await t.pump();
    await t.pump(const Duration(milliseconds: 400));
    expect(_row('r210'), findsOneWidget);
    expect(_row('r69'), findsNothing, reason: 'the window still starts at r70');
  });

  testWidgets('revealing an id that is not a row does nothing', (t) async {
    t.view.physicalSize = _physical;
    t.view.devicePixelRatio = _dpr;
    addTearDown(t.view.reset);
    final reveal = ValueNotifier<String?>(null);
    addTearDown(reveal.dispose);
    await t.pumpWidget(_app(_rows(220), reveal));
    await t.pump(const Duration(milliseconds: 300));

    reveal.value = 'no-such-row';
    await t.pump();
    await t.pump(const Duration(milliseconds: 400));
    expect(t.takeException(), isNull);
    expect(find.byKey(const Key('timeline')), findsOneWidget);
    expect(_row('r69'), findsNothing, reason: 'nothing grew for an unknown id');
  });
}
