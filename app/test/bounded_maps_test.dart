// What bounds the controller's per-turn timing and subagent title maps, and
// what happens when the bound is hit.
//
// Every timing case here goes through update() -> _groupedRows, because that is
// the only path that records a turn's start: the controller writes _turnStartMs
// only for a turn it is watching run ("if (running) _turnStartMs.putIfAbsent").
// turnSecondsForTest on its own only reads, and returns null for a turn this
// client never saw run, on purpose, rather than inventing a start that would
// report a duration nobody measured.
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

/// Rows for a turn the app is watching run. A group is live only while it is
/// the tail of the window and the session can still be stopped.
List<rs.Row> _liveTurn(String turn) => [
      {'rowId': 1, 'kind': 'turnHeader', 'turnId': turn},
      {'rowId': 2, 'kind': 'userInput', 'origin': 'realUser',
       'text': 'go', 'turnId': turn},
      {'rowId': 3, 'kind': 'toolCall', 'toolName': 'Read',
       'status': 'running', 'turnId': turn},
      {'rowId': 4, 'kind': 'assistantText', 'text': 'x',
       'state': 'streaming', 'turnId': turn},
    ];

/// The same turn after it closed. No durationMs unless one is passed: a header
/// without one is the case where the frozen measurement is the only record of
/// how long the turn took.
List<rs.Row> _finishedTurn(String turn, {int? durationMs}) => [
      {'rowId': 11, 'kind': 'turnHeader', 'turnId': turn,
       'state': 'completedSuccess', 'durationMs': ?durationMs},
      {'rowId': 12, 'kind': 'userInput', 'origin': 'realUser',
       'text': 'go', 'turnId': turn},
      {'rowId': 13, 'kind': 'toolCall', 'toolName': 'Read',
       'status': 'success', 'turnId': turn},
      {'rowId': 14, 'kind': 'assistantText', 'text': 'done',
       'state': 'complete', 'turnId': turn},
    ];

/// One publish of a window, through the real entry point.
void _publish(StateSessionController c, List<rs.Row> rows,
        {required bool canStop}) =>
    c.update(rs.ConversationState(
      status: rs.ConversationStatus.live,
      snapshot: rs.ConversationSnapshot(
        seq: 1,
        rows: rs.RowsWindow(window: rows, totalCount: rows.length),
        rest: {
          'control': {'canStop': canStop},
        },
      ),
    ));

/// One turn as the app really sees it: it runs, then it closes. The start is
/// recorded while it runs; the frozen duration is recorded when the closed
/// window is published.
void _runTurn(StateSessionController c, String turn, {int? durationMs}) {
  _publish(c, _liveTurn(turn), canStop: true);
  _publish(c, _finishedTurn(turn, durationMs: durationMs), canStop: false);
}

void main() {
  group('turn timing', () {
    test('under the cap nothing is dropped', () {
      var ms = 1000000;
      final c = _c(() => DateTime.fromMillisecondsSinceEpoch(ms));
      for (var i = 0; i < 100; i++) {
        ms += 1000;
        _runTurn(c, 't$i');
      }
      expect(c.turnTimingEntries, 100);
      expect(c.turnFrozenEntries, 100);
    });

    test('past the cap it holds at the cap and drops the oldest turns', () {
      var ms = 1000000;
      final c = _c(() => DateTime.fromMillisecondsSinceEpoch(ms));
      for (var i = 0; i < 700; i++) {
        ms += 1000;
        _runTurn(c, 't$i');
      }
      expect(c.turnTimingEntries, StateSessionController.turnTimingCap);
      expect(c.turnFrozenEntries, StateSessionController.turnTimingCap);
    });

    test('a turn in the current window is never dropped, however old', () {
      var ms = 1000000;
      final c = _c(() => DateTime.fromMillisecondsSinceEpoch(ms));
      _publish(c, _liveTurn('oldest'), canStop: true);
      ms += 7000;
      _publish(c, _finishedTurn('oldest'), canStop: false); // freezes 7s
      expect(c.turnSecondsForTest('oldest', false), 7);
      // 700 more turns, each published with the old turn still in the window.
      for (var i = 0; i < 700; i++) {
        ms += 1000;
        _publish(c, [..._finishedTurn('oldest'), ..._liveTurn('t$i')],
            canStop: true);
      }
      ms += 50000;
      expect(c.turnSecondsForTest('oldest', false), 7,
          reason: 'frozen duration survives and is not re-measured');
    });

    // The consequence, pinned so it is a decision and not a surprise: the wire
    // has no turn timestamps, so a turn whose entry the bound dropped and that
    // then comes back into view has no measurement behind it. It reads no
    // duration rather than a fabricated 0 s.
    test('a dropped turn that returns has no measurement, and reads none', () {
      var ms = 1000000;
      final c = _c(() => DateTime.fromMillisecondsSinceEpoch(ms));
      _publish(c, _liveTurn('first'), canStop: true);
      ms += 9000;
      _publish(c, _finishedTurn('first'), canStop: false);
      expect(c.turnSecondsForTest('first', false), 9);
      for (var i = 0; i < 700; i++) {
        ms += 1000;
        _runTurn(c, 't$i');
      }
      expect(c.turnTimingEntries, StateSessionController.turnTimingCap);
      ms += 30000;
      _publish(c, _finishedTurn('first'), canStop: false);
      expect(c.turnSecondsForTest('first', false), isNull,
          reason: 'a start this client never held is not a measurement');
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
      // 900 turns, each one published twice: live while it runs, then closed.
      // A finished turn on its own contributes nothing to these maps - its
      // duration comes from its header's durationMs - so the session has to be
      // one the app actually watched run to reach the cap at all.
      var ms = 1000000;
      final c = _c(() => DateTime.fromMillisecondsSinceEpoch(ms));
      for (var i = 0; i < 900; i++) {
        ms += 1000;
        _runTurn(c, 't$i');
      }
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
