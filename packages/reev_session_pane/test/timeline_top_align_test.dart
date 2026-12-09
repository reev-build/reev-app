// Short conversations hug the top; once content overflows the viewport the
// list is the normal bottom-anchored reversed list (no row-count jump).
import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

import 'support/shipped_rows.dart';

Widget _app(SessionPaneController c) => MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ReevTheme.zaiDark(),
      supportedLocales: const [Locale('en')],
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      home: SessionPane(rowBuilder: shippedRowBuilder(), controller: c),
    );

FixtureController _rows(int n) => FixtureController(SessionPaneState(
      title: 'r',
      modelLabel: 'm',
      rows: [
        for (var i = 0; i < n; i++)
          UserInputRow('u$i', text: 'message number $i'),
      ],
    ));

void main() {
  void phone(WidgetTester t) {
    t.view.physicalSize = const Size(360, 800);
    t.view.devicePixelRatio = 1.0;
    addTearDown(t.view.reset);
  }

  testWidgets('few rows: first row sits at the top', (t) async {
    phone(t);
    await t.pumpWidget(_app(_rows(3)));
    await t.pumpAndSettle();
    expect(t.getTopLeft(find.text('message number 0')).dy, lessThan(200));
  });

  testWidgets('overflowing rows (still under 60): newest at bottom, scrolls',
      (t) async {
    phone(t);
    await t.pumpWidget(_app(_rows(40)));
    await t.pumpAndSettle();
    final last = t.getBottomLeft(find.text('message number 39')).dy;
    expect(last, greaterThan(500)); // bottom-anchored, not the top
    expect(find.text('message number 0'), findsNothing); // lazy, scrolled off
  });

  testWidgets('50 short rows that overflow do not jump at any count',
      (t) async {
    phone(t);
    for (final n in [29, 30, 31]) {
      await t.pumpWidget(_app(_rows(n)));
      await t.pumpAndSettle();
      final first = find.text('message number 0');
      final top = first.evaluate().isEmpty ? null : t.getTopLeft(first).dy;
      // 29..31 user bubbles overflow 800pt: always bottom-anchored.
      expect(top, isNull, reason: 'n=$n');
    }
  });

  // A row count under the 60-row threshold that also fits the viewport still
  // hugs the top. 7 is the largest count that fits at 360x800 now that a row is
  // the shipped one: at 8 the list starts to overflow and at 10 the first row
  // is no longer built. The old fixture said 45 because its turn headers drew
  // nothing; a header is a drawn line in the shipped row, so that count could
  // never fit and the test described a world without height.
  testWidgets('rows that FIT still hug the top (no row-count jump)',
      (t) async {
    phone(t);
    await t.pumpWidget(_app(_rows(7)));
    await t.pumpAndSettle();
    expect(t.getTopLeft(find.text('message number 0')).dy, lessThan(200));
  });
}
