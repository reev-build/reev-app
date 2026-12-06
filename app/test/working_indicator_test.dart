// Between the send and the first token the turn has nothing but its header and
// the user's own row, so no work group was emitted and the screen showed
// nothing at all: the working indicator is the running group's tail, and the
// group did not exist yet.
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
          'control': {'canStop': canStop, 'phase': canStop ? 'running' : 'idle'},
        },
      ),
    );

/// A turn that has been accepted and produced nothing yet.
List<Row> waitingRows() => [
      {'rowId': 1, 'kind': 'turnHeader', 'turnId': 't1'},
      {'rowId': 2, 'kind': 'userInput', 'text': 'fix it', 'turnId': 't1'},
    ];

void main() {
  test('a live turn with no work rows still carries the working group', () {
    final c = controller();
    c.update(stateWith(waitingRows(), canStop: true));
    final groups = c.state.value.rows.whereType<WorkedForRow>().toList();
    expect(groups, hasLength(1),
        reason: 'the working indicator is the running group tail');
    expect(groups.single.running, isTrue);
    expect(groups.single.items, isEmpty,
        reason: 'nothing has run yet, so there is nothing to list');
    c.dispose();
  });

  test('a finished turn with no work rows draws no group', () {
    final c = controller();
    c.update(stateWith(waitingRows(), canStop: false));
    expect(c.state.value.rows.whereType<WorkedForRow>(), isEmpty);
    c.dispose();
  });

  test('the waiting group gives way to the real one, not a second group', () {
    final c = controller();
    c.update(stateWith(waitingRows(), canStop: true));
    c.update(stateWith([
      ...waitingRows(),
      {'rowId': 3, 'kind': 'toolCall', 'toolName': 'Bash', 'status': 'running', 'turnId': 't1'},
    ], canStop: true));
    final groups = c.state.value.rows.whereType<WorkedForRow>().toList();
    expect(groups, hasLength(1));
    expect(groups.single.items, isNotEmpty);
    c.dispose();
  });
}
