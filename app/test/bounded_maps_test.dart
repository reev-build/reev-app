// What bounds the controller's per-turn timing and subagent title maps, and
// what happens when the bound is hit.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/screens/state_session_controller.dart';
import 'package:reev_session_pane/reev_session_pane.dart' as pane;
import 'package:reev_state/reev_state.dart' as rs;

StateSessionController _c(DateTime Function() now) => StateSessionController(
    sessionId: 's', loadOlderFn: () async {}, stopFn: () async {}, now: now);

rs.ConversationSnapshot _snap(
        {required List<String> running, required List<String> all}) =>
    rs.ConversationSnapshot(seq: 1, rest: {
      'subagents': {
        'childSessionIds': all,
        'running': [
          for (final id in running) {'childSessionId': id, 'title': 'T-$id'}
        ],
      },
    });

void main() {
  group('turn timing', () {
    test('under the cap nothing is dropped', () {
      var ms = 1000000;
      final c = _c(() => DateTime.fromMillisecondsSinceEpoch(ms));
      for (var i = 0; i < 100; i++) {
        c.turnSecondsForTest('t$i', false);
      }
      c.boundTurnTiming({});
      expect(c.turnTimingEntries, 100);
      expect(c.turnFrozenEntries, 100);
    });

    test('past the cap it holds at the cap and drops the oldest turns', () {
      var ms = 1000000;
      final c = _c(() => DateTime.fromMillisecondsSinceEpoch(ms));
      for (var i = 0; i < 700; i++) {
        c.turnSecondsForTest('t$i', false);
      }
      c.boundTurnTiming({});
      expect(c.turnTimingEntries, StateSessionController.turnTimingCap);
      expect(c.turnFrozenEntries, StateSessionController.turnTimingCap);
    });

    test('a turn in the current window is never dropped, however old', () {
      var ms = 1000000;
      final c = _c(() => DateTime.fromMillisecondsSinceEpoch(ms));
      c.turnSecondsForTest('oldest', true); // running: only the start is held
      ms += 7000;
      c.turnSecondsForTest('oldest', false); // freezes 7s
      for (var i = 0; i < 700; i++) {
        c.turnSecondsForTest('t$i', false);
      }
      c.boundTurnTiming({'oldest'});
      ms += 50000;
      expect(c.turnSecondsForTest('oldest', false), 7,
          reason: 'frozen duration survives and is not re-measured');
    });

    // The consequence, pinned so it is a decision and not a surprise: the wire
    // has no turn timestamps, so a dropped turn that comes back into view is
    // measured from now and reads 0.
    test('a dropped turn that returns reads 0 seconds', () {
      var ms = 1000000;
      final c = _c(() => DateTime.fromMillisecondsSinceEpoch(ms));
      c.turnSecondsForTest('first', true);
      ms += 9000;
      expect(c.turnSecondsForTest('first', false), 9);
      for (var i = 0; i < 700; i++) {
        c.turnSecondsForTest('t$i', false);
      }
      c.boundTurnTiming({});
      ms += 30000;
      expect(c.turnSecondsForTest('first', false), 0);
    });
  });

  group('subagent titles', () {
    test('titles of children that left the newest six are dropped', () {
      final c = _c(DateTime.now);
      final ids = [for (var i = 0; i < 20; i++) 'c$i'];
      // Every child runs once, so its title is recorded, then all have ended.
      for (final id in ids) {
        c.subagentRowsForTest(_snap(running: [id], all: ids));
      }
      expect(c.childTitlesForTest.length, lessThanOrEqualTo(8),
          reason: 'bounded by running + newest six, not by every child');
      final rows = c.subagentRowsForTest(_snap(running: [], all: ids));
      expect(rows.map((r) => r.id), ids.sublist(14),
          reason: 'the newest six ended children still render with titles');
      expect(rows.every((r) => r.title.startsWith('T-')), isTrue);
    });

    test('a running child keeps its title', () {
      final c = _c(DateTime.now);
      final rows = c.subagentRowsForTest(_snap(running: ['a'], all: ['a']));
      expect(rows.single.title, 'T-a');
      expect(c.childTitlesForTest.keys, ['a']);
    });
  });

  // Through the real publish path (update -> _groupedRows), not the method.
  group('publish path', () {
    List<rs.Row> turns(int from, int to) => [
          for (var i = from; i < to; i++) ...[
            {'rowId': i * 3 + 1, 'kind': 'turnHeader', 'turnId': 't$i',
             'state': 'completedSuccess'},
            {'rowId': i * 3 + 2, 'kind': 'userInput', 'origin': 'realUser',
             'text': 'go', 'turnId': 't$i'},
            {'rowId': i * 3 + 3, 'kind': 'toolCall', 'toolName': 'Read',
             'status': 'success', 'turnId': 't$i'},
          ]
        ];

    void feed(StateSessionController c, List<rs.Row> rows,
            {Map<String, dynamic>? control}) =>
        c.update(rs.ConversationState(
          status: rs.ConversationStatus.live,
          snapshot: rs.ConversationSnapshot(
            seq: 1,
            rows: rs.RowsWindow(window: rows, totalCount: rows.length),
            rest: {'control': control ?? {'canStop': false}},
          ),
        ));

    test('publishing a long session holds the timing maps at the cap', () {
      final c = _c(DateTime.now);
      // Three windows of 300 turns each: 900 turns seen, 300 in the last one.
      feed(c, turns(0, 300));
      feed(c, turns(300, 600));
      // 600 seen, 300 in the window: the 88 oldest of the other 300 go.
      expect(c.turnTimingEntries, StateSessionController.turnTimingCap);
      feed(c, turns(600, 900));
      expect(c.turnTimingEntries, StateSessionController.turnTimingCap);
      expect(c.turnFrozenEntries, StateSessionController.turnTimingCap);
      c.dispose();
    });

    // Case 10: a running turn's start comes from activeWorks and is not reset
    // by the bound or by later publishes.
    test('a running turn keeps counting from activeWorks across publishes and the bound', () {
      var ms = 10000000;
      final c = _c(() => DateTime.fromMillisecondsSinceEpoch(ms));
      List<rs.Row> running() => [
            {'rowId': 1, 'kind': 'turnHeader', 'turnId': 'live'},
            {'rowId': 2, 'kind': 'userInput', 'origin': 'realUser',
             'text': 'go', 'turnId': 'live'},
            {'rowId': 3, 'kind': 'toolCall', 'toolName': 'Read',
             'status': 'running', 'turnId': 'live'},
            {'rowId': 4, 'kind': 'assistantText', 'text': 'x',
             'state': 'streaming', 'turnId': 'live'},
          ];
      final control = {
        'canStop': true,
        'activeWorks': [
          {'startedAt': 10000000 - 5000}
        ],
      };
      // Old finished turns first, so the bound has something to trim.
      feed(c, turns(0, 300));
      feed(c, turns(300, 600));
      ms = 10000000;
      feed(c, running(), control: control);
      var g = c.state.value.rows.whereType<pane.WorkedForRow>().single;
      expect(g.running, isTrue);
      expect(g.startedAt!.millisecondsSinceEpoch, 10000000 - 5000);
      ms += 4000;
      feed(c, running(), control: control);
      g = c.state.value.rows.whereType<pane.WorkedForRow>().single;
      expect(g.startedAt!.millisecondsSinceEpoch, 10000000 - 5000,
          reason: 'start is the server value, not re-stamped per publish');
      expect(c.turnTimingEntries,
          lessThanOrEqualTo(StateSessionController.turnTimingCap));
      c.dispose();
    });
  });
}
