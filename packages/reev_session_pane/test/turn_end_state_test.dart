// Work-group header states and default-open rule (reference
// ConversationTurnGroup.AssistantHistoryStatus, conversationTurnRenderUnits
// normalizeRenderUnitPosition): interrupted reads "Stopped" and opens, failed
// keeps "Worked for" and opens, a turn with no answer outside opens, and a
// normal finished turn stays folded.
import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

import 'support/shipped_rows.dart';

import 'scroll_off_tests.dart';

Future<void> _pump(WidgetTester t, WorkedForRow w, {bool answer = true}) async {
  t.view.physicalSize = const Size(360, 800);
  t.view.devicePixelRatio = 1.0;
  addTearDown(t.view.reset);
  final c = FixtureController(SessionPaneState(
    title: 't',
    modelLabel: 'm',
    rows: [
      const UserInputRow('u1', text: 'go'),
      w,
      if (answer)
        const AssistantTextRow('a1', markdown: 'final answer', timeLabel: '01:00 PM'),
    ],
  ));
  await t.pumpWidget(MaterialApp(
    theme: ReevTheme.zaiDark(),
    localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
    home: SessionPane(rowBuilder: shippedRowBuilder(), controller: c),
  ));
  await t.pump(const Duration(milliseconds: 400));
}

const _items = [
  ToolCallRow('t1', toolName: 'Read', payload: {'path': 'a.dart'}),
];

void main() {
  scrollOffTests();
  testWidgets('finished turn folds and says Worked for', (t) async {
    await _pump(t, const WorkedForRow('w1', seconds: 6, items: _items));
    expect(find.textContaining('Worked for'), findsOneWidget);
    expect(find.text('Read'), findsNothing);
  });

  testWidgets('interrupted turn says Stopped and opens', (t) async {
    await _pump(t,
        const WorkedForRow('w1',
            seconds: 6, items: _items, end: WorkedTurnEnd.interrupted));
    expect(find.text('Stopped'), findsOneWidget);
    expect(find.textContaining('Worked for'), findsNothing);
    expect(find.text('Read'), findsOneWidget);
  });

  testWidgets('failed turn keeps Worked for and opens', (t) async {
    await _pump(t,
        const WorkedForRow('w1',
            seconds: 6, items: _items, end: WorkedTurnEnd.failed));
    expect(find.textContaining('Worked for'), findsOneWidget);
    expect(find.text('Read'), findsOneWidget);
  });

  testWidgets('turn with no answer outside the group opens', (t) async {
    await _pump(
        t, const WorkedForRow('w1', seconds: 6, items: _items, answered: false),
        answer: false);
    expect(find.textContaining('Worked for'), findsOneWidget);
    expect(find.text('Read'), findsOneWidget);
  });

  testWidgets('turn that goes interrupted re-opens a group the user closed',
      (t) async {
    t.view.physicalSize = const Size(360, 800);
    t.view.devicePixelRatio = 1.0;
    addTearDown(t.view.reset);
    SessionPaneState st(WorkedTurnEnd end, {bool running = false}) =>
        SessionPaneState(title: 't', modelLabel: 'm', rows: [
          const UserInputRow('u1', text: 'go'),
          WorkedForRow('w1',
              seconds: 6, items: _items, running: running, end: end),
          const AssistantTextRow('a1', markdown: 'x', timeLabel: '01:00 PM'),
        ]);
    final c = FixtureController(st(WorkedTurnEnd.completed, running: true));
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiDark(),
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      home: SessionPane(rowBuilder: shippedRowBuilder(), controller: c),
    ));
    await t.pump(const Duration(milliseconds: 400));
    await t.tap(find.byKey(const Key('worked-for')));
    await t.pump(const Duration(milliseconds: 300));
    expect(find.text('Read'), findsNothing, reason: 'user closed it');
    (c.state as ValueNotifier<SessionPaneState>).value =
        st(WorkedTurnEnd.interrupted);
    await t.pump(const Duration(milliseconds: 400));
    expect(find.text('Stopped'), findsOneWidget);
    expect(find.text('Read'), findsOneWidget);
  });
}
