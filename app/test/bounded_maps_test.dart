// What bounds the controller's per-turn timing and subagent title maps, and
// what happens when the bound is hit.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/screens/state_session_controller.dart';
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
}
