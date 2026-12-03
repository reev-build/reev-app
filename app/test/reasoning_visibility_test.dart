import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/screens/state_session_controller.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';
import 'package:reev_state/reev_state.dart';
import 'package:reev_timeline_rows/reev_timeline_rows.dart';

StateSessionController controller({bool Function()? showReasoning}) =>
    StateSessionController(
      sessionId: 's1',
      loadOlderFn: () async {},
      stopFn: () async {},
      showReasoningFn: showReasoning,
    );

ConversationState stateWith(List<Row> rows) => ConversationState(
      status: ConversationStatus.live,
      snapshot: ConversationSnapshot(
          seq: 1, rows: RowsWindow(window: rows, totalCount: rows.length)),
    );

final reasoningOnlyTurn = <Row>[
  {'rowId': 1, 'kind': 'turnHeader', 'turnId': 't1'},
  {'rowId': 2, 'kind': 'userInput', 'text': 'go', 'turnId': 't1'},
  {'rowId': 3, 'kind': 'reasoning', 'text': 'first', 'turnId': 't1'},
  {'rowId': 4, 'kind': 'reasoning', 'text': 'second', 'turnId': 't1'},
  {'rowId': 5, 'kind': 'reasoning', 'text': 'third', 'turnId': 't1'},
];

void main() {
  // Device finding (894ebcf): the CI-kept session screen can lose the
  // showReasoningFn wiring; a controller without it must still hide
  // reasoning by default, never fall back to showing it.
  test('default (no setting fn): reasoning rows stay hidden', () {
    final c = controller();
    c.update(stateWith(reasoningOnlyTurn));
    expect(c.state.value.rows.whereType<ReasoningRow>(), isEmpty);
    c.dispose();
  });

  // The exact failing device run: one turn, six tools, six trailing
  // reasoning rows whose turnId does not match the tool group (the engine
  // does not stamp it), so they never fold into the worked-for summary.
  // With the controller unwired (no setting fn) every one still hid behind
  // `?? true` before this fix.
  test('device run: trailing no-turnId reasoning hides without wiring', () {
    final rows = <Row>[
      {'rowId': 1, 'kind': 'userInput', 'text': 'open example.com', 'turnId': 't1'},
      for (var i = 0; i < 6; i++)
        {'rowId': 10 + i, 'kind': 'toolCall', 'toolCallId': 'tc$i', 'toolName': 'Browser', 'status': 'success', 'input': {}, 'turnId': 't1'},
      for (var i = 0; i < 6; i++)
        {'rowId': 20 + i, 'kind': 'reasoning', 'state': 'complete', 'durationMs': 500, 'text': 'step $i'},
      {'rowId': 30, 'kind': 'assistantText', 'text': 'the answer', 'turnId': 't1'},
    ];
    final c = controller();
    c.update(stateWith(rows));
    final visible = c.state.value.rows;
    expect(visible.whereType<ReasoningRow>(), isEmpty);
    expect(visible.whereType<WorkedForRow>(), hasLength(1));
    expect(visible.whereType<AssistantTextRow>().single.markdown, 'the answer');
    c.dispose();
  });

  // Reasoning absorbed into a WorkedForRow renders below the collapsed
  // group in the pane, so it is stripped from the items too when off.
  test('work group items drop reasoning when off, keep it when on', () {
    final rows = <Row>[
      {'rowId': 1, 'kind': 'userInput', 'text': 'go', 'turnId': 't1'},
      {'rowId': 2, 'kind': 'toolCall', 'toolCallId': 'tc1', 'toolName': 'Bash', 'status': 'success', 'input': {}, 'turnId': 't1'},
      {'rowId': 3, 'kind': 'reasoning', 'state': 'complete', 'text': 'trailing thought', 'turnId': 't1'},
      {'rowId': 4, 'kind': 'assistantText', 'text': 'done', 'turnId': 't1'},
    ];
    final off = controller(showReasoning: () => false);
    off.update(stateWith(rows));
    final group = off.state.value.rows.whereType<WorkedForRow>().single;
    expect(group.items.whereType<ReasoningRow>(), isEmpty);
    expect(group.items.whereType<ToolCallRow>(), hasLength(1));
    off.dispose();
    final on = controller(showReasoning: () => true);
    on.update(stateWith(rows));
    final groupOn = on.state.value.rows.whereType<WorkedForRow>().single;
    expect(groupOn.items.whereType<ReasoningRow>(), hasLength(1));
    on.dispose();
  });

  // User ruling (device finding): with reasoning off, NO loose reasoning
  // rows render at all - one per turn still left a row between every step.
  test('showReasoning off: no reasoning rows render', () {
    final c = controller(showReasoning: () => false);
    c.update(stateWith(reasoningOnlyTurn));
    expect(c.state.value.rows.whereType<ReasoningRow>(), isEmpty);
    c.dispose();
  });

  test('the filter applies across every turn', () {
    final rows = [
      ...reasoningOnlyTurn,
      {'rowId': 6, 'kind': 'turnHeader', 'turnId': 't2'},
      {'rowId': 7, 'kind': 'reasoning', 'text': 't2 first', 'turnId': 't2'},
      {'rowId': 8, 'kind': 'reasoning', 'text': 't2 second', 'turnId': 't2'},
    ];
    final c = controller(showReasoning: () => false);
    c.update(stateWith(rows));
    expect(c.state.value.rows.whereType<ReasoningRow>(), isEmpty);
    c.dispose();
  });

  test('reasoning inside a work group stays grouped either way', () {
    final rows = <Row>[
      {'rowId': 1, 'kind': 'turnHeader', 'turnId': 't1'},
      {'rowId': 2, 'kind': 'userInput', 'text': 'go', 'turnId': 't1'},
      {'rowId': 3, 'kind': 'reasoning', 'state': 'complete', 'durationMs': 900, 'text': 'plan', 'turnId': 't1'},
      {'rowId': 4, 'kind': 'toolCall', 'toolCallId': 'tc1', 'toolName': 'Bash', 'status': 'success', 'input': {'command': 'ls'}, 'turnId': 't1'},
      {'rowId': 5, 'kind': 'assistantText', 'text': 'done', 'turnId': 't1'},
    ];
    final c = controller(showReasoning: () => false);
    c.update(stateWith(rows));
    final visible = c.state.value.rows;
    expect(visible.whereType<ReasoningRow>(), isEmpty);
    // The turn's work folds into the single WorkedForRow summary (the
    // user's "merge into the worked-for summary" alternative).
    expect(visible.whereType<WorkedForRow>(), hasLength(1));
    expect(visible.whereType<AssistantTextRow>().single.markdown, 'done');
    c.dispose();
  });

  test('refreshView re-applies after a live toggle', () {
    var show = true;
    final c = controller(showReasoning: () => show);
    c.update(stateWith(reasoningOnlyTurn));
    expect(c.state.value.rows.whereType<ReasoningRow>(), hasLength(3));
    show = false;
    c.refreshView();
    expect(c.state.value.rows.whereType<ReasoningRow>(), isEmpty);
    show = true;
    c.refreshView();
    expect(c.state.value.rows.whereType<ReasoningRow>(), hasLength(3));
    c.dispose();
  });

  // Renders the actual timeline widgets (the same ReevConversationRowView
  // the session screen's row builder uses) from the controller's filtered
  // output: no collapsed thinking chips in Arabic, answer still there.
  testWidgets('rendered timeline has no thinking rows when reasoning is off',
      (t) async {
    final rows = <Row>[
      {'rowId': 1, 'kind': 'turnHeader', 'turnId': 't1'},
      {'rowId': 2, 'kind': 'userInput', 'text': 'نفّذ', 'turnId': 't1'},
      {'rowId': 3, 'kind': 'reasoning', 'state': 'complete', 'durationMs': 1200, 'text': 'يفكّر في الخطة', 'turnId': 't1'},
      {'rowId': 4, 'kind': 'reasoning', 'state': 'complete', 'durationMs': 800, 'text': 'خطوة ثانية', 'turnId': 't1'},
      {'rowId': 5, 'kind': 'assistantText', 'text': 'الجواب النهائي', 'turnId': 't1'},
    ];
    final c = controller(showReasoning: () => false);
    c.update(stateWith(rows));
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiDark(),
      locale: const Locale('ar'),
      home: Scaffold(
        body: Directionality(
          textDirection: TextDirection.rtl,
          child: ListView(children: [
            for (final r in c.state.value.rows)
              if (c.rawRow(r.id) != null)
                ReevConversationRowView(row: c.rawRow(r.id)!),
          ]),
        ),
      ),
    ));
    await t.pump();
    expect(find.textContaining('فكّر'), findsNothing);
    expect(find.text('الجواب النهائي'), findsOneWidget);
    expect(t.takeException(), isNull);
    c.dispose();
  });
}
