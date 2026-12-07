import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';

Widget _app(Widget home) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      debugShowCheckedModeBanner: false,
      home: Scaffold(body: Center(child: home)),
    );

void main() {
  testWidgets('a diff longer than the 240 cap builds only visible lines',
      (t) async {
    t.view.physicalSize = const Size(500, 500);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(_app(DiffView(hunks: [
      DiffHunk(oldStart: 1, newStart: 1, lines: [
        for (var i = 0; i < 5000; i++) i.isEven ? '+add $i' : '-del $i',
      ]),
    ])));
    await t.pump();
    // Rows are Text.rich now (the preview draws spans, not plain strings), so
    // the row text is the span's plain text, without the +/- marker.
    final built = find
        .byWidgetPredicate((w) =>
            w is Text &&
            (w.textSpan?.toPlainText().startsWith('add ') ?? false))
        .evaluate()
        .length;
    expect(built, lessThan(60), reason: '$built lines built for 5000');
    expect(find.text('add 0'), findsOneWidget);
    expect(find.text('add 4998'), findsNothing);
    // The glass adds its own 2px of border around the 240 cap.
    expect(t.getSize(find.byType(DiffView)).height,
        inInclusiveRange(DiffView.maxHeight, DiffView.maxHeight + 4));
  });

  testWidgets('a short diff builds every line (content-sized)', (t) async {
    await t.pumpWidget(_app(DiffView(hunks: const [
      DiffHunk(oldStart: 1, newStart: 1, lines: ['+alpha', '-beta', '+gamma']),
    ])));
    await t.pump();
    expect(find.text('alpha'), findsOneWidget);
    expect(find.text('gamma'), findsOneWidget);
    // Content-sized: the body stops at the rows it has, not at the cap.
    expect(t.getSize(find.byType(DiffView)).height,
        lessThan(DiffView.maxHeight));
  });
}
