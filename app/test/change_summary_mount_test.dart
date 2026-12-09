// The turn's file-change summary, reached the way a reader reaches it: the
// controller builds the turn's rows from the wire, and the pane's own
// SessionPane draws them. MessageChangeSummaryPanel existed with no render
// site at all - its only callers were tests pumping it directly, which is how
// a built-but-unmounted surface stays built-but-unmounted. So this test never
// pumps the panel: it pumps the surface that would have to draw it and looks
// for the panel inside.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/screens/state_session_controller.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';
import 'package:reev_state/reev_state.dart';

StateSessionController controller() => StateSessionController(
      sessionId: 's1',
      loadOlderFn: () async {},
      stopFn: () async {},
    );

ConversationState stateWith(List<Row> rows) => ConversationState(
      status: ConversationStatus.live,
      snapshot: ConversationSnapshot(
          seq: 1, rows: RowsWindow(window: rows, totalCount: rows.length)),
    );

/// The shape the reference's turn header carries (v4ConversationFileChanges
/// Result: files/additions/deletions/state/items[]), and the shape
/// reev_state's TurnHeaderRow already parses off the row.
Map<String, dynamic> fileChanges() => {
      'files': 2,
      'additions': 12,
      'deletions': 3,
      'state': 'active',
      'items': [
        {
          'path': 'lib/src/widgets/row_view.dart',
          'additions': 9,
          'deletions': 1,
          'writeCount': 1,
          'toolNames': ['Edit'],
          'patches': [],
        },
        {
          'path': 'lib/src/model/rows.dart',
          'additions': 3,
          'deletions': 2,
          'writeCount': 1,
          'toolNames': ['Edit'],
          'patches': [],
        },
      ],
    };

List<Row> turn({Map<String, dynamic>? summary}) => [
      {
        'rowId': 1,
        'kind': 'turnHeader',
        'turnId': 't1',
        'state': 'completedSuccess',
        'fileChanges': ?summary,
      },
      {'rowId': 2, 'kind': 'userInput', 'text': 'change two files', 'turnId': 't1'},
      {
        'rowId': 3,
        'kind': 'toolCall',
        'toolCallId': 'tc1',
        'toolName': 'Edit',
        'status': 'success',
        'input': {},
        'turnId': 't1',
      },
      {'rowId': 4, 'kind': 'assistantText', 'text': 'Both edited.', 'turnId': 't1'},
    ];

Widget surface(StateSessionController c) => MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ReevTheme.zaiDark(),
      locale: const Locale('en'),
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      home: SessionPane(controller: c),
    );

void main() {
  test('the turn header\'s fileChanges becomes a row at the turn\'s tail', () {
    final c = controller();
    c.update(stateWith(turn(summary: fileChanges())));
    final rows = c.state.value.rows;
    final summaries = rows.whereType<ChangeSummaryRow>().toList();
    expect(summaries, hasLength(1),
        reason: 'the header carried a summary and nothing emitted a row for it');
    expect(summaries.single.files, hasLength(2));
    expect(summaries.single.added, 12);
    expect(summaries.single.removed, 3);
    // The turn's tail, not the top: the answer comes first, the summary closes
    // the turn (reference ConversationTurnGroup.tsx:1579).
    expect(rows.last, isA<ChangeSummaryRow>(),
        reason: 'the summary has to be the turn\'s last row, got ${rows.map((r) => r.runtimeType).toList()}');
    c.dispose();
  });

  testWidgets('the conversation surface draws the panel and its file list',
      (t) async {
    final c = controller();
    c.update(stateWith(turn(summary: fileChanges())));
    await t.pumpWidget(surface(c));
    await t.pump();

    // Through the surface: the panel is inside the conversation, and it says
    // what the turn changed.
    expect(find.byType(MessageChangeSummaryPanel), findsOneWidget,
        reason: 'the surface did not draw the summary the controller emitted');
    expect(find.text('2 files changed'), findsOneWidget);
    // The counts are one Text.rich ("+12 -3"), so they are found as rich text.
    expect(find.textContaining('+12', findRichText: true), findsOneWidget);
    expect(find.textContaining('-3', findRichText: true), findsOneWidget);

    // Collapsed by default, and the toggle opens the per-file list: a panel
    // that renders its header and nothing else would pass every check above.
    expect(find.byKey(const Key('cs-file-lib/src/widgets/row_view.dart')),
        findsNothing);
    await t.tap(find.byKey(const Key('cs-toggle')));
    await t.pumpAndSettle();
    expect(find.byKey(const Key('cs-file-lib/src/widgets/row_view.dart')),
        findsOneWidget);
    expect(find.byKey(const Key('cs-file-lib/src/model/rows.dart')),
        findsOneWidget);
    expect(t.takeException(), isNull);
    c.dispose();
  });

  testWidgets('a turn whose header carries no summary draws no panel',
      (t) async {
    final c = controller();
    c.update(stateWith(turn()));
    await t.pumpWidget(surface(c));
    await t.pump();
    expect(find.byType(MessageChangeSummaryPanel), findsNothing,
        reason: 'a summary nobody sent must not be invented on the client');
    c.dispose();
  });
}
