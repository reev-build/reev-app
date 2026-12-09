// The live "Working" indicator at the tail of a running turn hides when
// something else is already the progress feedback (reference
// chatLoadingVisibility.ts). The controller sets WorkedForRow.loadingBlocked.
import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

import 'support/shipped_rows.dart';

import 'scroll_off_tests.dart';

Future<void> _pump(WidgetTester t, {required bool blocked}) async {
  t.view.physicalSize = const Size(360, 800);
  t.view.devicePixelRatio = 1.0;
  addTearDown(t.view.reset);
  final c = FixtureController(SessionPaneState(
    title: 't',
    modelLabel: 'm',
    rows: [
      const UserInputRow('u1', text: 'go'),
      WorkedForRow('w1',
          seconds: 3,
          running: true,
          loadingBlocked: blocked,
          items: const [
            ToolCallRow('t1', toolName: 'Read', payload: {'path': 'a.dart'}),
          ]),
    ],
  ));
  await t.pumpWidget(MaterialApp(
    theme: ReevTheme.zaiDark(),
    localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
    home: SessionPane(rowBuilder: shippedRowBuilder(), controller: c),
  ));
  await t.pump(const Duration(milliseconds: 400));
}

void main() {
  scrollOffTests();
  testWidgets('running turn shows the indicator by default', (t) async {
    await _pump(t, blocked: false);
    expect(find.byType(ReevWorkingIndicator), findsOneWidget);
  });

  testWidgets('blocked turn hides the indicator, keeps the header', (t) async {
    await _pump(t, blocked: true);
    expect(find.byType(ReevWorkingIndicator), findsNothing);
    expect(find.textContaining('Working for'), findsOneWidget);
  });
}
