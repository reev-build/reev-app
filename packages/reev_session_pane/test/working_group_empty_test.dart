// The state nobody had drawn: a live turn that has produced nothing yet. The
// work group carries the working indicator at its tail, so an empty running
// group must draw the indicator on its own - no header, no empty box, nothing
// that pretends something ran.
import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';

Widget _host(Widget child) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      home: Scaffold(
        body: Align(
          alignment: Alignment.topLeft,
          child: SizedBox(width: 360, child: child),
        ),
      ),
    );

WorkedForRow _waiting() => WorkedForRow('worked:t1',
    seconds: null,
    running: true,
    startedAt: DateTime.now().subtract(const Duration(seconds: 3)),
    items: const []);

void main() {
  testWidgets('an empty running group draws the working indicator alone',
      (t) async {
    await t.pumpWidget(_host(RowView(_waiting())));
    await t.pump(const Duration(milliseconds: 100));
    expect(find.byType(ReevWorkingIndicator), findsOneWidget);
    expect(find.byType(TurnGroupHeader), findsNothing);
  });

  testWidgets('an empty group that is not running draws nothing', (t) async {
    await t.pumpWidget(_host(RowView(WorkedForRow('worked:t1',
        seconds: 4, running: false, items: const []))));
    await t.pump(const Duration(milliseconds: 100));
    expect(find.byType(ReevWorkingIndicator), findsNothing);
    expect(find.byType(TurnGroupHeader), findsNothing);
  });

  testWidgets('the empty-group render, for the eye', (t) async {
    await t.pumpWidget(_host(RowView(_waiting())));
    await t.pump(const Duration(milliseconds: 300));
    await expectLater(find.byType(RowView),
        matchesGoldenFile('goldens/working_group_empty.png'));
  });
}
