// The case-table regression tests for tool-call row ordering and group
// collapse (Ahmed 00:31: old first, new at the bottom in order, never
// scrambled; expand/collapse stable in every case). A group may be live only
// in a turn that can still be live: the window's tail turn, in a session
// that can be stopped, whose header has not closed. Rows of every other turn
// are settled (running/pending tool -> cancelled, stuck streaming ->
// complete) so neither the group nor the card inside it spins forever.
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
        {bool canStop = false, int? workStart}) =>
    ConversationState(
      status: ConversationStatus.live,
      snapshot: ConversationSnapshot(
        seq: 1,
        rows: RowsWindow(window: rows, totalCount: rows.length),
        rest: {
          'control': {
            'canStop': canStop,
            if (workStart != null)
              'activeWorks': [
                {'startedAt': workStart}
              ],
          },
        },
      ),
    );

Row hdr(String turn, String state, [int rowId = 1]) =>
    {'rowId': rowId, 'kind': 'turnHeader', 'turnId': turn, 'state': state};
Row user(String turn, String text, int rowId) =>
    {'rowId': rowId, 'kind': 'userInput', 'text': text, 'turnId': turn};
Row tool(String turn, String id, String status, int rowId) => {
      'rowId': rowId,
      'kind': 'toolCall',
      'toolCallId': id,
      'toolName': 'Bash',
      'status': status,
      'input': {'command': id},
      'turnId': turn
    };
Row answer(String turn, int rowId) => {
      'rowId': rowId,
      'kind': 'assistantText',
      'text': 'done $turn',
      'turnId': turn,
      'state': 'complete'
    };

WorkedForRow group(StateSessionController c, String turn) =>
    c.state.value.rows.whereType<WorkedForRow>().firstWhere(
        (g) => g.id == 'worked:$turn' || g.id.startsWith('worked:$turn#'));

void main() {
  test('case 2/3: results arriving out of order never move a row', () {
    final c = controller();
    c.update(stateWith([
      hdr('t1', 'running'), user('t1', 'go', 2),
      tool('t1', 'c1', 'running', 3), tool('t1', 'c2', 'running', 4),
      tool('t1', 'c3', 'running', 5),
    ], canStop: true));
    // Results land c3, c1, c2; the answer closes the turn.
    c.update(stateWith([
      hdr('t1', 'completedSuccess'), user('t1', 'go', 2),
      {...tool('t1', 'c1', 'success', 3)}, {...tool('t1', 'c2', 'success', 4)},
      {...tool('t1', 'c3', 'success', 5)}, answer('t1', 6),
    ]));
    final g = group(c, 't1');
    expect(g.running, isFalse);
    expect(
        g.items.whereType<ToolCallRow>().map((t) => t.payload['input']),
        ['{"command":"c1"}', '{"command":"c2"}', '{"command":"c3"}'],
        reason: 'display order is start order, not result order');
    c.dispose();
  });

  test('case 4: a call started in t1 does not keep t1 live once t2 runs', () {
    final c = controller();
    c.update(stateWith([
      hdr('t1', 'completedSuccess'), user('t1', 'first', 2),
      tool('t1', 'c1', 'running', 3),
      hdr('t2', 'running', 4), user('t2', 'second', 5),
      tool('t2', 'c2', 'running', 6),
    ], canStop: true, workStart: 5000));
    final g1 = group(c, 't1');
    expect(g1.running, isFalse, reason: 't1 is over; only the tail turn lives');
    expect(g1.startedAt, isNull,
        reason: "an old turn's clock must not start from the new turn's work");
    final g2 = group(c, 't2');
    expect(g2.running, isTrue);
    expect(g2.startedAt?.millisecondsSinceEpoch, 5000);
    c.dispose();
  });

  test('case 5: a call that never returns folds with its turn and reads cancelled', () {
    final c = controller();
    c.update(stateWith([
      hdr('t1', 'completedSuccess'), user('t1', 'go', 2),
      tool('t1', 'c1', 'running', 3), answer('t1', 4),
    ]));
    final g = group(c, 't1');
    expect(g.running, isFalse,
        reason: 'a closed turn cannot be held open by a row');
    expect(g.items.whereType<ToolCallRow>().single.running, isFalse,
        reason: 'the card inside stops spinning too');
    // Host and pane agree: the raw store carries the settled status.
    expect(c.rawRow('3')?['status'], 'cancelled');
    c.dispose();
  });

  test('case 6: a result that arrives after the turn ended updates in place', () {
    final c = controller();
    c.update(stateWith([
      hdr('t1', 'completedSuccess'), user('t1', 'go', 2),
      tool('t1', 'c1', 'running', 3), answer('t1', 4),
    ]));
    expect(group(c, 't1').running, isFalse);
    c.update(stateWith([
      hdr('t1', 'completedSuccess'), user('t1', 'go', 2),
      {...tool('t1', 'c1', 'success', 3)}, answer('t1', 4),
    ]));
    final g = group(c, 't1');
    expect(g.running, isFalse, reason: 'a late result never re-opens the turn');
    expect(c.rawRow('3')?['status'], 'success',
        reason: 'the settle never rewrites a real result');
    c.dispose();
  });

  test('case 11: a dead old session with no headers folds its stuck rows', () {
    final c = controller();
    c.update(stateWith([
      user('t1', 'go', 1), tool('t1', 'c1', 'running', 2), answer('t1', 3),
    ]));
    final g = group(c, 't1');
    expect(g.running, isFalse,
        reason: 'a session that cannot be stopped has no live work');
    expect(c.rawRow('2')?['status'], 'cancelled');
    c.dispose();
  });

  test('case 12: continuing an old session keeps its stale turns folded', () {
    final c = controller();
    c.update(stateWith([
      user('t1', 'go', 1), tool('t1', 'c1', 'running', 2), answer('t1', 3),
      hdr('t2', 'running', 4), user('t2', 'again', 5),
      tool('t2', 'c2', 'running', 6),
    ], canStop: true, workStart: 5000));
    final g1 = group(c, 't1');
    expect(g1.running, isFalse);
    expect(g1.startedAt, isNull);
    expect(c.rawRow('2')?['status'], 'cancelled');
    expect(group(c, 't2').running, isTrue);
    c.dispose();
  });

  test('case 13: a marker between tool rounds splits groups in order, ids stable', () {
    List<Row> rows() => [
          hdr('t1', 'completedSuccess'), user('t1', 'go', 2),
          tool('t1', 'c1', 'success', 3),
          {'rowId': 4, 'kind': 'marker', 'markerType': 'compact', 'turnId': 't1'},
          tool('t1', 'c2', 'success', 5), answer('t1', 6),
        ];
    final c = controller();
    c.update(stateWith(rows()));
    List<String> ids() =>
        c.state.value.rows.map((r) => r.id).toList(growable: false);
    expect(ids(), ['2', 'worked:t1', '4', 'worked:t1#2', '6']);
    c.update(stateWith(rows()));
    expect(ids(), ['2', 'worked:t1', '4', 'worked:t1#2', '6'],
        reason: 'a rebuild must not renumber the groups');
    c.dispose();
  });

  test('case 14: a steer userInput mid-turn stays in place', () {
    final c = controller();
    c.update(stateWith([
      hdr('t1', 'completedSuccess'), user('t1', 'go', 2),
      tool('t1', 'c1', 'success', 3),
      {'rowId': 4, 'kind': 'userInput', 'text': 'also this', 'turnId': 't1',
       'origin': 'steer'},
      tool('t1', 'c2', 'success', 5), answer('t1', 6),
    ]));
    expect(c.state.value.rows.map((r) => r.id),
        ['2', 'worked:t1', '4', 'worked:t1#2', '6']);
    c.dispose();
  });

  test('case 15: a stuck streaming reasoning row settles with its turn', () {
    final c = controller();
    c.update(stateWith([
      hdr('t1', 'completedSuccess'), user('t1', 'go', 2),
      {'rowId': 3, 'kind': 'reasoning', 'text': 'thinking', 'turnId': 't1',
       'state': 'streaming'},
      tool('t1', 'c1', 'success', 4), answer('t1', 5),
    ]));
    expect(group(c, 't1').running, isFalse);
    expect(c.rawRow('3')?['state'], 'complete');
    c.dispose();
  });

  test('case 18: a row waiting on the user is never settled', () {
    final c = controller();
    c.update(stateWith([
      hdr('t1', 'completedInterrupted', 1), user('t1', 'go', 2),
      tool('t1', 'c1', 'awaitingApproval', 3),
    ]));
    expect(c.rawRow('3')?['status'], 'awaitingApproval',
        reason: 'an unanswered approval must stay actionable');
    expect(group(c, 't1').items.whereType<ToolCallRow>().single.needsAction,
        isTrue);
    c.dispose();
  });

  test('the live tail turn still runs, header closed still folds while live', () {
    final c = controller();
    // Mid-flight: tail turn, stoppable, header still open -> live.
    c.update(stateWith([
      hdr('t1', 'running'), user('t1', 'go', 2),
      tool('t1', 'c1', 'running', 3),
    ], canStop: true, workStart: 5000));
    expect(group(c, 't1').running, isTrue);
    // The header closed but canStop has not dropped yet (same batch on the
    // wire, but fed apart here): the closed header wins. No answer row, so
    // the group is still the tail and only the header gate can fold it.
    c.update(stateWith([
      hdr('t1', 'completedSuccess'), user('t1', 'go', 2),
      {...tool('t1', 'c1', 'success', 3)},
    ], canStop: true));
    expect(group(c, 't1').running, isFalse,
        reason: 'a closed header outranks a lagging canStop');
    c.dispose();
  });
}
