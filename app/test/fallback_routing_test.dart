// What the app does with a row kind this build does not know, and which of the
// invented rows reach the pane's fallback.
//
// session_screen.dart:840-841 is the routing rule: `final raw =
// _c.rawRow(row.id); if (raw == null) return null;` - null makes the pane draw
// row_view.dart, anything else is drawn by the shipped row. For the shipped row
// the question is the kind: one it does not know used to draw
// SizedBox.shrink() (row_view.dart:74, `_ => null`), a silent gap where a row
// existed. shippedRowMap rewrites those to 'unreadable' so ReevUnreadableRow
// draws the reference's neutral line.
//
// The end-to-end test mounts the app, because a test that pumps
// ReevConversationRowView directly proves the mapping and never the wiring: the
// screen could go back to passing the raw map and every assertion below it
// would still pass.
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:intl/date_symbol_data_local.dart' show initializeDateFormatting;
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/app.dart';
import 'package:reev_app/router.dart';
import 'package:reev_app/screens/active_composer_base.dart';
import 'package:reev_app/screens/session_screen.dart';
import 'package:reev_app/screens/state_session_controller.dart';
import 'package:reev_app/shell/app_state.dart';
import 'package:reev_app/shell/services.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart'
    show QueuedInputRow, TimelineScrollMemory, UserInputRow, WorkedForRow,
        WorkflowRunRow;
import 'package:reev_state/reev_state.dart';
import 'package:reev_timeline_rows/reev_timeline_rows.dart'
    show ReevConversationRowView, ReevRowClock, ReevUnreadableRow;

import 'support.dart';
import 'support/test_sessions_index.dart';

DateTime _pin() => DateTime(2026, 1, 1, 21, 33);

StateSessionController controller() => StateSessionController(
      sessionId: 's1',
      loadOlderFn: () async {},
      stopFn: () async {},
    );

ConversationState stateWith(List<Row> rows,
        {List<Map<String, dynamic>> queue = const [],
        Map<String, dynamic>? workflowRuns}) =>
    ConversationState(
      status: ConversationStatus.live,
      snapshot: ConversationSnapshot(
        seq: 1,
        rows: RowsWindow(window: rows, totalCount: rows.length),
        queueItems: queue,
        workflowRuns: workflowRuns,
        rest: const {
          'control': {'canStop': true},
        },
      ),
    );

/// Every row id the pane would draw, with its type, for a failure message that
/// says which rows the fixture actually produced.
String describeRows(StateSessionController c) => c.state.value.rows
    .map((r) => '${r.runtimeType}(${r.id})')
    .join(', ');

/// Mounts the real app on the session route and feeds it [rows] through the
/// transport, which is the only path that reaches session_screen.dart's _row.
Future<void> mountApp(WidgetTester t, List<Row> rows,
    {List<Map<String, dynamic>> queue = const [],
    Map<String, dynamic>? workflowRuns}) async {
  t.view.physicalSize = const Size(390 * 2, 844 * 2);
  t.view.devicePixelRatio = 2;
  addTearDown(t.view.reset);
  final tr = FakeTransport();
  await t.pumpWidget(ProviderScope(
    overrides: [
      demoSessionsIndexOverride,
      sessionClockProvider.overrideWithValue(_pin),
      localeProvider.overrideWith((_) => const Locale('en')),
      themeModeProvider.overrideWith((_) => ReevThemeMode.zaiLight),
      conversationTransportProvider.overrideWithValue(tr),
      composerPortProvider.overrideWithValue(FakePort()),
      activeComposerBaseProvider.overrideWith((_) => (
            workspace: const WorkspaceKey('/w'),
            scope: const ComposerScope('ns', 'host', 'p')
          )),
      hookReviewGateProvider.overrideWith((_) => false),
    ],
    child: MediaQuery(
      data: const MediaQueryData(size: Size(390, 844), disableAnimations: true),
      child: ReevRowClock(
        now: _pin,
        child: ReevApp(router: buildRouter(initialLocation: Routes.session('s1'))),
      ),
    ),
  ));
  for (var i = 0; i < 3; i++) {
    await t.pump(const Duration(milliseconds: 100));
  }
  tr.onFrame!(
      'sub1',
      ConversationFrame.snapshot(
          ConversationSnapshot(
              seq: 1,
              rows: RowsWindow(window: rows, totalCount: rows.length, firstRowId: 1),
              queueItems: queue,
              workflowRuns: workflowRuns,
              rest: const {
                'revision': 7,
                'control': {'canStop': true},
              }),
          toSeq: 1));
  for (var i = 0; i < 6; i++) {
    await t.pump(const Duration(milliseconds: 150));
  }
}

void main() {
  setUpAll(() async => initializeDateFormatting());
  setUp(TimelineScrollMemory.shared.clear);

  test('a known kind passes through untouched', () {
    final raw = <String, dynamic>{'rowId': 1, 'kind': 'assistantText'};
    expect(shippedRowMap(raw), same(raw));
  });

  test('an unknown kind becomes unreadable, and keeps its id', () {
    final mapped =
        shippedRowMap(<String, dynamic>{'rowId': 7, 'kind': 'mysteryKind'});
    expect(mapped['kind'], 'unreadable');
    expect(mapped['rowId'], 7);
  });

  testWidgets('the app draws the unreadable line for a kind it does not know',
      (t) async {
    await mountApp(t, [
      {'rowId': 1, 'kind': 'turnHeader', 'turnIndex': 1, 'turnId': 't1'},
      {
        'rowId': 2,
        'kind': 'userInput',
        'origin': 'realUser',
        'text': 'hello from a known row',
        'turnId': 't1',
      },
      {'rowId': 7, 'kind': 'mysteryKind', 'turnId': 't1'},
    ]);
    // Control: the transcript mounted and drew a known row.
    expect(find.text('hello from a known row'), findsWidgets);
    // The finding: the unknown kind is a line, not a gap.
    expect(find.byType(ReevUnreadableRow), findsOneWidget);
  });

  // End to end: the same three kinds, mounted through the app, asserting the
  // fallback's drawing is on screen. The routing tests above prove the id the
  // app looks up; these prove the screen it lands on.
  testWidgets('a worked group is drawn by the app for an invented row', (t) async {
    await mountApp(t, [
      {'rowId': 1, 'kind': 'turnHeader', 'turnIndex': 1, 'turnId': 't1'},
      {
        'rowId': 2,
        'kind': 'userInput',
        'origin': 'realUser',
        'text': 'hello',
        'turnId': 't1'
      },
      {
        'rowId': 3,
        'kind': 'toolCall',
        'toolName': 'Bash',
        'toolCallId': 'tc1',
        'status': 'success',
        'turnId': 't1',
      },
    ]);
    // Control: a wire row in the same transcript reaches the shipped row.
    expect(find.text('hello'), findsWidgets);
    // The invented row: the collapsed group header the pane's row draws.
    expect(find.textContaining('Worked'), findsWidgets);
  });

  testWidgets('a queued input is drawn by the app for an invented row', (t) async {
    await mountApp(
      t,
      [
        {'rowId': 1, 'kind': 'turnHeader', 'turnIndex': 1, 'turnId': 't1'},
        {
          'rowId': 2,
          'kind': 'userInput',
          'origin': 'realUser',
          'text': 'hello',
          'turnId': 't1'
        },
      ],
      queue: [
        {'queueItemId': 'q1', 'text': 'queued message one'},
      ],
    );
    // Control first: the wire row in the same transcript still renders.
    expect(find.text('hello'), findsWidgets);
    expect(find.text('queued message one'), findsWidgets);
  });

  testWidgets('a workflow run is drawn by the app for an invented row', (t) async {
    await mountApp(
      t,
      [
        {'rowId': 1, 'kind': 'turnHeader', 'turnIndex': 1, 'turnId': 't1'},
        {
          'rowId': 2,
          'kind': 'userInput',
          'origin': 'realUser',
          'text': 'hello',
          'turnId': 't1'
        },
      ],
      workflowRuns: {
        'runs': [
          // No 'name' key: the v4 reducer builds a run from runId, toolCallId,
          // status, usage, actors, nodes and lastEventSequence and never sets a
          // run-level name (v4_workflow/reducer.rs:70-76). A fixture that invents
          // one describes a wire shape production does not send.
          {'runId': 'run-1', 'status': 'running'},
        ],
      },
    );
    // Control first: the wire row in the same transcript still renders.
    expect(find.text('hello'), findsWidgets);
    // The invented row: the run digest. No launching tool call in this
    // transcript, so the run has no name and the card draws the catalog's word -
    // never the run id, which is data (ref-TaskWorkflowRunLines.tsx:160).
    expect(find.text('Workflow'), findsWidgets);
    expect(
        t.widgetList<Text>(find.byType(Text))
            .map((w) => w.data ?? '')
            .where((x) => x.contains('run-1')),
        isEmpty);
  });

  test('an unrecognised wire kind keeps its wire id, so the shipped row draws it',
      () {
    final c = controller();
    c.update(stateWith([
      {'rowId': 1, 'kind': 'turnHeader', 'turnId': 't1'},
      {'rowId': 7, 'kind': 'mysteryKind', 'turnId': 't1'},
    ]));
    expect(c.rawRow('7'), isNotNull);
    c.dispose();
  });

  // The three kinds the app hands to the pane's fallback, each with a wire
  // fixture that actually produces the row. The row must exist before its id is
  // asserted absent: a fixture that produced nothing would make the null check
  // pass for the wrong reason, which is the vacuity this test exists to avoid.
  test('a worked group exists in the pane and its id is not a raw row', () {
    final c = controller();
    c.update(stateWith([
      {'rowId': 1, 'kind': 'turnHeader', 'turnIndex': 1, 'turnId': 't1'},
      {
        'rowId': 2,
        'kind': 'toolCall',
        'toolName': 'Bash',
        'toolCallId': 'tc1',
        'status': 'success',
        'turnId': 't1',
      },
    ]));
    final rows = c.state.value.rows;
    final worked = rows.whereType<WorkedForRow>().toList();
    expect(worked, isNotEmpty, reason: 'pane rows: ${describeRows(c)}');
    expect(c.rawRow(worked.first.id), isNull,
        reason: 'worked id \${worked.first.id}');
    c.dispose();
  });

  test('a queued input exists in the pane and its id is not a raw row', () {
    final c = controller();
    c.update(stateWith(
      [
        {'rowId': 1, 'kind': 'turnHeader', 'turnIndex': 1, 'turnId': 't1'},
        {
          'rowId': 2,
          'kind': 'userInput',
          'origin': 'realUser',
          'text': 'hello',
          'turnId': 't1'
        },
      ],
      queue: [
        {'queueItemId': 'q1', 'text': 'queued message one'},
      ],
    ));
    final rows = c.state.value.rows;
    final queued = rows.whereType<QueuedInputRow>().toList();
    expect(queued, isNotEmpty, reason: 'pane rows: ${describeRows(c)}');
    expect(queued.first.id, 'queue:q1');
    expect(c.rawRow(queued.first.id), isNull);
    c.dispose();
  });

  test('a workflow run exists in the pane and its id is not a raw row', () {
    final c = controller();
    c.update(stateWith(
      [
        {'rowId': 1, 'kind': 'turnHeader', 'turnIndex': 1, 'turnId': 't1'},
        {
          'rowId': 2,
          'kind': 'userInput',
          'origin': 'realUser',
          'text': 'hello',
          'turnId': 't1'
        },
      ],
      workflowRuns: {
        'runs': [
          // No 'name' key: the v4 reducer builds a run from runId, toolCallId,
          // status, usage, actors, nodes and lastEventSequence and never sets a
          // run-level name (v4_workflow/reducer.rs:70-76). A fixture that invents
          // one describes a wire shape production does not send.
          {'runId': 'run-1', 'status': 'running'},
        ],
      },
    ));
    final rows = c.state.value.rows;
    final run = rows.whereType<WorkflowRunRow>().toList();
    expect(run, isNotEmpty, reason: 'pane rows: ${describeRows(c)}');
    expect(run.first.id, 'workflow:run-1');
    expect(c.rawRow(run.first.id), isNull);
    c.dispose();
  });

  test('a wire row exists in the pane and IS a raw row (the control)', () {
    final c = controller();
    c.update(stateWith([
      {'rowId': 1, 'kind': 'turnHeader', 'turnIndex': 1, 'turnId': 't1'},
      {
        'rowId': 2,
        'kind': 'userInput',
        'origin': 'realUser',
        'text': 'hello',
        'turnId': 't1'
      },
    ]));
    final user = c.state.value.rows.whereType<UserInputRow>().toList();
    expect(user, isNotEmpty, reason: 'pane rows: ${describeRows(c)}');
    expect(c.rawRow(user.first.id), isNotNull);
    c.dispose();
  });
}
