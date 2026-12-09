import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart'
    show GlobalMaterialLocalizations, Locale, MaterialApp;
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart' as tc;

/// The app renders every card itself through `rowBuilder`. Before this, that
/// also switched composition off, so the group card could never appear in the
/// shipped app. These tests pin the two halves of the fix: a run still groups,
/// and a lone row still renders exactly the one card the host built.
SessionPaneState stateWith(List<ConversationRow> tools) => SessionPaneState(
      title: 'grouping',
      modelLabel: 'm',
      contextUsage: 0.1,
      rows: [
        const TurnHeaderRow('h1', turnIndex: 1),
        const UserInputRow('u1', text: 'fix the parser'),
        WorkedForRow('w1', seconds: 9, running: false, items: tools),
        const AssistantTextRow('a1', markdown: 'Done.'),
      ],
    );

const threeEdits = [
  ToolCallRow('e1', toolName: 'Edit', payload: {'path': 'lib/a.dart'}),
  ToolCallRow('e2', toolName: 'Edit', payload: {'path': 'lib/b.dart'}),
  ToolCallRow('e3', toolName: 'Edit', payload: {'path': 'lib/c.dart'}),
];

/// What the app does: handle tool rows, return null for everything else so the
/// pane keeps its own rendering.
Widget? hostCard(BuildContext c, ConversationRow row, Widget _) =>
    row is ToolCallRow
        ? Text('HOST-${row.id}', textDirection: TextDirection.ltr)
        : null;

Widget host(SessionPaneController c) => MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ReevTheme.zaiDark(),
      locale: const Locale('en'),
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: GlobalMaterialLocalizations.delegates,
      home: SessionPane(controller: c, rowBuilder: hostCard),
    );

Future<void> openTurnGroup(WidgetTester t) async {
  await t.tap(find.text('Worked for 9 s'));
  await t.pumpAndSettle();
}

void main() {
  testWidgets('three consecutive edits fold into one group card whose children '
      'are the host cards', (t) async {
    await t.pumpWidget(host(FixtureController(stateWith(threeEdits))));
    await openTurnGroup(t);
    // The run grouped: one card for three edits, not three cards.
    expect(find.byType(tc.ToolGroupCard), findsOneWidget);
    expect(find.text('3 files'), findsOneWidget);
    // A completed run carries no note, so the card starts closed and none of
    // its children are built. The header opens it, and closes it again.
    expect(find.text('HOST-e1'), findsNothing);
    expect(find.text('HOST-e2'), findsNothing);
    expect(find.text('HOST-e3'), findsNothing);
    await t.tap(find.text('3 files'));
    await t.pumpAndSettle();
    // Opened: the children are on screen, and they are the host's widgets.
    expect(find.text('HOST-e1'), findsOneWidget);
    expect(find.text('HOST-e2'), findsOneWidget);
    expect(find.text('HOST-e3'), findsOneWidget);
    await t.tap(find.text('3 files'));
    await t.pumpAndSettle();
    expect(find.text('HOST-e1'), findsNothing);
    // The package's own card never renders in this path.
    expect(find.byType(tc.ToolCard), findsOneWidget); // the group card itself
  });

  testWidgets('a lone tool row renders exactly the one card the host built',
      (t) async {
    await t.pumpWidget(host(FixtureController(stateWith(const [
      ToolCallRow('e1', toolName: 'Edit', payload: {'path': 'lib/a.dart'}),
    ]))));
    await openTurnGroup(t);
    expect(find.byType(tc.ToolGroupCard), findsNothing);
    expect(find.text('HOST-e1'), findsOneWidget);
    expect(find.byType(tc.ToolCard), findsNothing);
  });

  testWidgets('a run groups and the row after it stays single', (t) async {
    await t.pumpWidget(host(FixtureController(stateWith(const [
      ToolCallRow('r1', toolName: 'Read', payload: {'path': 'a.dart'}),
      ToolCallRow('r2', toolName: 'Read', payload: {'path': 'b.dart'}),
      ToolCallRow('b1', toolName: 'Bash', payload: {'command': 'flutter test'}),
    ]))));
    await openTurnGroup(t);
    expect(find.text('Explore'), findsOneWidget);
    expect(find.text('HOST-b1'), findsOneWidget);
    // A completed run carries no note, so the explore group starts closed and
    // the two reads are not built yet. The header opens it, and closes it again.
    expect(find.text('HOST-r1'), findsNothing);
    expect(find.text('HOST-r2'), findsNothing);
    await t.tap(find.text('Explore'));
    await t.pumpAndSettle();
    // Opened: both reads are there, as the host's cards.
    expect(find.text('HOST-r1'), findsOneWidget);
    expect(find.text('HOST-r2'), findsOneWidget);
    await t.tap(find.text('Explore'));
    await t.pumpAndSettle();
    expect(find.text('HOST-r1'), findsNothing);
  });
}
