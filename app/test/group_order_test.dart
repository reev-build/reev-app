// Ids and order of what the controller hands the pane.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/screens/state_session_controller.dart';
import 'package:reev_session_pane/reev_session_pane.dart';
import 'package:reev_state/reev_state.dart';

StateSessionController controller() => StateSessionController(
      sessionId: 's1',
      loadOlderFn: () async {},
      stopFn: () async {},
    );

ConversationState stateWith(List<Row> rows,
        {bool canStop = false, Map<String, dynamic> rest = const {}}) =>
    ConversationState(
      status: ConversationStatus.live,
      snapshot: ConversationSnapshot(
        seq: 1,
        rows: RowsWindow(window: rows, totalCount: rows.length),
        rest: {
          'control': {'canStop': canStop},
          ...rest,
        },
      ),
    );

void main() {
  test('two groups in one turn get two ids, the first keeps the plain one', () {
    final c = controller();
    c.update(stateWith([
      {'rowId': 1, 'kind': 'turnHeader', 'turnId': 't1'},
      {'rowId': 2, 'kind': 'userInput', 'origin': 'realUser', 'text': 'go', 'turnId': 't1'},
      {'rowId': 3, 'kind': 'toolCall', 'toolName': 'Read', 'status': 'success', 'turnId': 't1'},
      // A prompt the engine injected mid-turn ends the first group.
      {'rowId': 4, 'kind': 'userInput', 'origin': 'background', 'text': 'note', 'turnId': 't1'},
      {'rowId': 5, 'kind': 'toolCall', 'toolName': 'Bash', 'status': 'success', 'turnId': 't1'},
    ]));
    final ids = [for (final g in c.state.value.rows.whereType<WorkedForRow>()) g.id];
    expect(ids, ['worked:t1', 'worked:t1#2']);
    c.dispose();
  });

  test('rows come out in wire order: user, group, answer', () {
    final c = controller();
    c.update(stateWith([
      {'rowId': 1, 'kind': 'turnHeader', 'turnId': 't1'},
      {'rowId': 2, 'kind': 'userInput', 'origin': 'realUser', 'text': 'go', 'turnId': 't1'},
      {'rowId': 3, 'kind': 'toolCall', 'toolName': 'Read', 'status': 'success', 'turnId': 't1'},
      {'rowId': 4, 'kind': 'toolCall', 'toolName': 'Bash', 'status': 'error', 'turnId': 't1'},
      {'rowId': 5, 'kind': 'toolCall', 'toolName': 'Grep', 'status': 'success', 'turnId': 't1'},
      {'rowId': 6, 'kind': 'assistantText', 'text': 'done', 'turnId': 't1', 'state': 'complete'},
    ]));
    final rows = c.state.value.rows;
    expect(rows.map((r) => r.runtimeType).toList(),
        [UserInputRow, WorkedForRow, AssistantTextRow]);
    final g = rows.whereType<WorkedForRow>().single;
    expect(g.items.map((r) => r.id).toList(), ['3', '4', '5'],
        reason: 'the failed call keeps its place in the group');
    c.dispose();
  });

  test('subagent strip: ended children oldest first, live ones last', () {
    final c = controller();
    Map<String, dynamic> rest({required List running}) => {
          'subagents': {
            'revision': 1,
            'childSessionIds': ['c1', 'c2', 'c3'],
            'running': running,
            'endedTotal': 3 - running.length,
          },
        };
    final rows = <Row>[
      {'rowId': 1, 'kind': 'userInput', 'origin': 'realUser', 'text': 'go', 'turnId': 't1'},
    ];
    // Titles are learned while a child runs.
    c.update(stateWith(rows, rest: rest(running: [
      {'childSessionId': 'c1', 'title': 'one'},
      {'childSessionId': 'c2', 'title': 'two'},
      {'childSessionId': 'c3', 'title': 'three'},
    ])));
    c.update(stateWith(rows, rest: rest(running: [
      {'childSessionId': 'c3', 'title': 'three'},
    ])));
    final ids = [for (final a in c.state.value.rows.whereType<SubagentRow>()) a.id];
    expect(ids, ['c1', 'c2', 'c3']);
    c.dispose();
  });
}
