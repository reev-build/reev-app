// The turn group's `running` flag is a turn boundary, not a per-snapshot
// guess: between two tool rounds no tool is running and no row is streaming,
// and a flag that drops there folds the whole group (and every tool card in
// it) and re-opens it on the next delta.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/screens/state_session_controller.dart';
import 'package:reev_session_pane/reev_session_pane.dart';
import 'package:reev_state/reev_state.dart';

StateSessionController controller() => StateSessionController(
      sessionId: 's1',
      loadOlderFn: () async {},
      stopFn: () async {},
    );

ConversationState stateWith(List<Row> rows, {required bool canStop}) =>
    ConversationState(
      status: ConversationStatus.live,
      snapshot: ConversationSnapshot(
        seq: 1,
        rows: RowsWindow(window: rows, totalCount: rows.length),
        rest: {
          'control': {'canStop': canStop},
        },
      ),
    );

/// A turn mid-flight: the intro and both tool calls are already complete and
/// nothing is streaming (the gap before the next assistant delta). No final
/// answer row yet, so the group is the last row in the timeline.
List<Row> gapRows() => [
      {'rowId': 1, 'kind': 'turnHeader', 'turnId': 't1'},
      {'rowId': 2, 'kind': 'userInput', 'text': 'fix it', 'turnId': 't1'},
      {'rowId': 3, 'kind': 'assistantText', 'text': 'Let me look.', 'turnId': 't1', 'state': 'complete'},
      {'rowId': 4, 'kind': 'toolCall', 'toolName': 'Read', 'status': 'success', 'turnId': 't1'},
      {'rowId': 5, 'kind': 'toolCall', 'toolName': 'Bash', 'status': 'success', 'turnId': 't1'},
    ];

void main() {
  test('a live session keeps its last group running between tool rounds', () {
    final c = controller();
    c.update(stateWith(gapRows(), canStop: true));
    final g = c.state.value.rows.whereType<WorkedForRow>().single;
    expect(g.running, isTrue,
        reason: 'no tool running and nothing streaming, but the turn is live');
    c.dispose();
  });

  test('a finished session does not keep the group running', () {
    final c = controller();
    c.update(stateWith(gapRows(), canStop: false));
    final g = c.state.value.rows.whereType<WorkedForRow>().single;
    expect(g.running, isFalse);
    c.dispose();
  });

  test('a finished turn followed by a new message is not live', () {
    final c = controller();
    c.update(stateWith([
      ...gapRows(),
      {'rowId': 6, 'kind': 'assistantText', 'text': 'Fixed.', 'turnId': 't1', 'state': 'complete'},
      {'rowId': 7, 'kind': 'userInput', 'text': 'next', 'turnId': 't2'},
    ], canStop: true));
    final groups = c.state.value.rows.whereType<WorkedForRow>().toList();
    expect(groups, hasLength(1));
    expect(groups.single.running, isFalse,
        reason: 'the group is no longer the last row in the timeline');
    c.dispose();
  });

  test('the live group start is still taken from the server work start', () {
    final c = controller();
    c.update(ConversationState(
      status: ConversationStatus.live,
      snapshot: ConversationSnapshot(
        seq: 1,
        rows: RowsWindow(window: gapRows(), totalCount: gapRows().length),
        rest: {
          'control': {
            'canStop': true,
            'activeWorks': [
              {'startedAt': 1000000}
            ],
          },
        },
      ),
    ));
    final g = c.state.value.rows.whereType<WorkedForRow>().single;
    expect(g.running, isTrue);
    expect(g.startedAt, isNotNull);
    c.dispose();
  });

  // Send-to-first-token gap: turn.started gives a running header, a live
  // control and the user row, and nothing else until the first token.
  List<Row> startedRows() => [
        {'rowId': 1, 'kind': 'turnHeader', 'turnId': 't1', 'state': 'running'},
        {'rowId': 2, 'kind': 'userInput', 'text': 'fix it', 'turnId': 't1'},
      ];

  test('a started turn with no reply yet already shows the Working group', () {
    final c = controller();
    c.update(stateWith(startedRows(), canStop: true));
    final g = c.state.value.rows.whereType<WorkedForRow>().single;
    expect(g.running, isTrue);
    expect(g.items, isEmpty);
    expect(g.id, 'worked:t1');
    c.dispose();
  });

  test('the first real group takes over the same id', () {
    final c = controller();
    c.update(stateWith([
      ...startedRows(),
      {'rowId': 3, 'kind': 'toolCall', 'toolName': 'Read', 'status': 'running', 'turnId': 't1'},
    ], canStop: true));
    final g = c.state.value.rows.whereType<WorkedForRow>().single;
    expect(g.id, 'worked:t1');
    expect(g.items, hasLength(1));
    c.dispose();
  });

  test('a settled session shows no Working group for the same rows', () {
    final c = controller();
    c.update(stateWith(startedRows(), canStop: false));
    expect(c.state.value.rows.whereType<WorkedForRow>(), isEmpty);
    c.dispose();
  });
}
