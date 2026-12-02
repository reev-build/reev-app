import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/screens/state_session_controller.dart';
import 'package:reev_session_pane/reev_session_pane.dart';
import 'package:reev_state/reev_state.dart';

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
  test('default (no setting fn): all reasoning rows render', () {
    final c = controller();
    c.update(stateWith(reasoningOnlyTurn));
    expect(c.state.value.rows.whereType<ReasoningRow>(), hasLength(3));
    c.dispose();
  });

  test('showReasoning off: only the turn\'s first reasoning row renders', () {
    final c = controller(showReasoning: () => false);
    c.update(stateWith(reasoningOnlyTurn));
    final rr = c.state.value.rows.whereType<ReasoningRow>().toList();
    expect(rr, hasLength(1));
    expect(rr.single.text, 'first');
    c.dispose();
  });

  test('the filter resets at each turn header', () {
    final rows = [
      ...reasoningOnlyTurn,
      {'rowId': 6, 'kind': 'turnHeader', 'turnId': 't2'},
      {'rowId': 7, 'kind': 'reasoning', 'text': 't2 first', 'turnId': 't2'},
      {'rowId': 8, 'kind': 'reasoning', 'text': 't2 second', 'turnId': 't2'},
    ];
    final c = controller(showReasoning: () => false);
    c.update(stateWith(rows));
    expect(c.state.value.rows.whereType<ReasoningRow>().map((r) => r.text),
        ['first', 't2 first']);
    c.dispose();
  });

  test('refreshView re-applies after a live toggle', () {
    var show = true;
    final c = controller(showReasoning: () => show);
    c.update(stateWith(reasoningOnlyTurn));
    expect(c.state.value.rows.whereType<ReasoningRow>(), hasLength(3));
    show = false;
    c.refreshView();
    expect(c.state.value.rows.whereType<ReasoningRow>(), hasLength(1));
    show = true;
    c.refreshView();
    expect(c.state.value.rows.whereType<ReasoningRow>(), hasLength(3));
    c.dispose();
  });
}
