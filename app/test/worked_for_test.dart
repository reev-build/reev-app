import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/screens/state_session_controller.dart';
import 'package:reev_session_pane/reev_session_pane.dart';
import 'package:reev_state/reev_state.dart';

StateSessionController controller({DateTime Function()? now}) =>
    StateSessionController(
      sessionId: 's1',
      loadOlderFn: () async {},
      stopFn: () async {},
      now: now,
    );

ConversationState stateWith(List<Row> rows, {bool canStop = false}) =>
    ConversationState(
      status: ConversationStatus.live,
      snapshot: ConversationSnapshot(
          seq: 1,
          rows: RowsWindow(window: rows, totalCount: rows.length),
          // A turn that is genuinely mid-flight always has control.canStop
          // set on the wire (the bridge raises it at turn.started); a group
          // is only live while it is there.
          rest: canStop
              ? {
                  'control': {'canStop': true}
                }
              : const {}),
    );

List<Row> turnRows({bool running = false, bool withAnswer = true}) => [
      {'rowId': 1, 'kind': 'turnHeader', 'turnId': 't1'},
      {'rowId': 2, 'kind': 'userInput', 'text': 'fix it', 'turnId': 't1'},
      {'rowId': 3, 'kind': 'assistantText', 'text': 'Let me look.', 'turnId': 't1'},
      {'rowId': 4, 'kind': 'toolCall', 'toolCallId': 'tc1', 'toolName': 'Read',
       'status': 'success', 'input': {'file_path': '/lib/a.dart'}, 'turnId': 't1'},
      {'rowId': 5, 'kind': 'toolCall', 'toolCallId': 'tc2', 'toolName': 'Bash',
       'status': running ? 'running' : 'success',
       'input': {'command': 'flutter test'}, 'turnId': 't1'},
      if (withAnswer)
        {'rowId': 6, 'kind': 'assistantText', 'text': 'Fixed.', 'turnId': 't1'},
    ];

void main() {
  test('one WorkedForRow per reply: intro + tools fold, answer stays out', () {
    final c = controller();
    c.update(stateWith(turnRows()));
    final rows = c.state.value.rows;
    final groups = rows.whereType<WorkedForRow>().toList();
    expect(groups, hasLength(1));
    final g = groups.single;
    expect(g.running, isFalse);
    // intro assistant text + 2 tool rows inside; the answer is outside.
    expect(g.items.whereType<AssistantTextRow>(), hasLength(1));
    expect(g.items.whereType<ToolCallRow>(), hasLength(2));
    expect(rows.whereType<AssistantTextRow>(), hasLength(1));
    expect(rows.whereType<AssistantTextRow>().single.markdown, 'Fixed.');
    // Group sits where the first grouped row was (right after the user input;
    // turnHeader rows are not emitted since the delta-18/104 de-clutter).
    expect(rows.indexOf(g), 1);
    c.dispose();
  });

  test('running group while a tool is still running', () {
    var ms = 1000000;
    final c = controller(now: () => DateTime.fromMillisecondsSinceEpoch(ms));
    c.update(stateWith(turnRows(running: true, withAnswer: false),
        canStop: true));
    final g = c.state.value.rows.whereType<WorkedForRow>().single;
    expect(g.running, isTrue);
    expect(g.seconds, 0);
    ms += 4000;
    c.update(stateWith(turnRows(running: true, withAnswer: false),
        canStop: true));
    final g2 = c.state.value.rows.whereType<WorkedForRow>().single;
    expect(g2.seconds, 4);
    // Freeze on completion: the answer's arrival marks the end of work.
    ms += 9000;
    c.update(stateWith(turnRows()));
    final g3 = c.state.value.rows.whereType<WorkedForRow>().single;
    expect(g3.running, isFalse);
    expect(g3.seconds, 13);
    // Frozen: later updates no longer advance it.
    ms += 30000;
    c.update(stateWith(turnRows()));
    expect(c.state.value.rows.whereType<WorkedForRow>().single.seconds, 13);
    c.dispose();
  });

  test('turns with no tool calls are never grouped', () {
    final c = controller();
    c.update(stateWith([
      {'rowId': 1, 'kind': 'userInput', 'text': 'hi', 'turnId': 't1'},
      {'rowId': 2, 'kind': 'assistantText', 'text': 'Hello!', 'turnId': 't1'},
    ]));
    expect(c.state.value.rows.whereType<WorkedForRow>(), isEmpty);
    c.dispose();
  });

  test('tool rows carry JSON input for the tool-cards builders', () {
    final c = controller();
    c.update(stateWith(turnRows()));
    final g = c.state.value.rows.whereType<WorkedForRow>().single;
    final read = g.items.whereType<ToolCallRow>().first;
    expect(read.payload['input'], '{"file_path":"/lib/a.dart"}');
    c.dispose();
  });
}
