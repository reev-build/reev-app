// A turn whose only tool failed (or waits on the user) renders that card on
// its own, with no "Worked for" header. The failed card is drawn outside the
// group, so a header would open onto an empty body. This pins the gate in
// row_view.dart (`toolItems.isNotEmpty || showThoughts`) and the reason for it.
// The card is the shipped one: _toolItems asks the host builder for every card
// (row_view.dart:832, :850), so this draws what the app draws. The family label
// ('Terminal') was the pane's own vocabulary; the reference names the tool, and
// so does the shipped card, so the assertion is the tool name.

import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

import 'scroll_off_tests.dart';
import 'support/shipped_rows.dart';

void main() {
  scrollOffTests();
  testWidgets('attention-only turn: card shows, no empty group', (t) async {
    t.view.physicalSize = const Size(360, 800);
    t.view.devicePixelRatio = 1.0;
    addTearDown(t.view.reset);
    final c = FixtureController(SessionPaneState(
      title: 't',
      modelLabel: 'm',
      rows: [
        const UserInputRow('u1', text: 'go'),
        const WorkedForRow('w1', seconds: 6, items: [
          ToolCallRow('t1', toolName: 'Bash', needsAction: true),
        ]),
        const AssistantTextRow('a1',
            markdown: 'final answer', timeLabel: '01:00 PM'),
      ],
    ));
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiDark(),
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      home: SessionPane(rowBuilder: shippedRowBuilder(), controller: c),
    ));
    await t.pump(const Duration(milliseconds: 400));
    expect(find.text('Bash'), findsOneWidget,
        reason: 'the failed card is visible, named as the tool the reference names');
    expect(find.text('Terminal'), findsNothing,
        reason: 'the family label was the pane\'s own vocabulary, not the '
            'reference\'s and not the shipped card\'s');
    expect(find.byKey(const Key('worked-for')), findsNothing,
        reason: 'no header that opens onto nothing');
    expect(find.textContaining('Worked for'), findsNothing);
  });
}
