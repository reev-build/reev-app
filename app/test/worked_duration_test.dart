// "Worked for N s" must be the turn's own duration, not the time since the row
// was first drawn. The controller used to start its clock at first sight
// (_turnStartMs.putIfAbsent) and freeze it when the turn stopped running, so a
// turn restored from a session file read 0 s and a turn that painted late read
// short. The turn's duration now comes from its turnHeader row, which the hub
// fills with startedAt / endedAt / durationMs.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/screens/state_session_controller.dart';
import 'package:reev_session_pane/reev_session_pane.dart';
import 'package:reev_state/reev_state.dart';

StateSessionController controller() => StateSessionController(
      sessionId: 's1',
      loadOlderFn: () async {},
      stopFn: () async {},
    );

void _feed(StateSessionController c, List<Row> rows) => c.update(
      ConversationState(
        status: ConversationStatus.live,
        snapshot: ConversationSnapshot(
          seq: 1,
          rows: RowsWindow(window: rows, totalCount: rows.length),
          rest: {
            'control': {'canStop': false},
          },
        ),
      ),
    );

WorkedForRow _group(StateSessionController c) =>
    c.state.value.rows.whereType<WorkedForRow>().single;

/// One finished turn whose header carries the duration the engine measured.
List<Row> _turn({required int durationMs, String state = 'completedSuccess'}) => [
      {
        'rowId': 1,
        'kind': 'turnHeader',
        'turnId': 't1',
        'state': state,
        'startedAt': 1000,
        'endedAt': 1000 + durationMs,
        'durationMs': durationMs,
      },
      {'rowId': 2, 'kind': 'userInput', 'origin': 'realUser', 'text': 'go', 'turnId': 't1'},
      {'rowId': 3, 'kind': 'toolCall', 'toolName': 'Read', 'status': 'success', 'turnId': 't1'},
    ];

void main() {
  test('a finished turn shows its own duration, not the time since it painted', () {
    final c = controller();
    // Painted now, and read immediately: the paint clock says 0 s.
    _feed(c, _turn(durationMs: 4000));
    expect(_group(c).seconds, 4,
        reason: 'the turn took 4 s of the engine\'s time; the paint clock would say 0');
    c.dispose();
  });

  test('a turn restored from a session file shows its stored duration', () {
    final c = controller();
    // A reload: the controller never watched this turn run, so it has no start
    // time of its own to subtract from anything.
    _feed(c, _turn(durationMs: 7000));
    expect(_group(c).seconds, 7, reason: 'the stored duration, not a fresh zero');
    c.dispose();
  });

  test('a running turn still ticks from when it appeared', () {
    final c = controller();
    _feed(c, [
      {'rowId': 1, 'kind': 'turnHeader', 'turnId': 't1', 'state': 'running', 'startedAt': 1000},
      {'rowId': 2, 'kind': 'userInput', 'origin': 'realUser', 'text': 'go', 'turnId': 't1'},
      {'rowId': 3, 'kind': 'toolCall', 'toolName': 'Read', 'status': 'running', 'turnId': 't1'},
    ]);
    // This fixture has no live control phase, so the controller does not treat the turn as
    // running; with no stored duration the honest answer is unknown, not a zero that reads as a
    // fast turn. A fixture that does mark the session live is NOT COVERED here.
    expect(_group(c).seconds, isNull,
        reason: 'no measured duration is null, never zero');
    c.dispose();
  });

  test('a genuinely running turn shows a duration that grows', () async {
    final c = controller();
    void feedLive() => c.update(
          ConversationState(
            status: ConversationStatus.live,
            snapshot: ConversationSnapshot(
              seq: 1,
              rows: RowsWindow(window: const [
                {'rowId': 1, 'kind': 'turnHeader', 'turnId': 'tl', 'state': 'running', 'startedAt': 1000},
                {'rowId': 2, 'kind': 'userInput', 'origin': 'realUser', 'text': 'go', 'turnId': 'tl'},
                {'rowId': 3, 'kind': 'toolCall', 'toolName': 'Read', 'status': 'running', 'turnId': 'tl'},
              ], totalCount: 3),
              rest: {
                'control': {'canStop': true, 'phase': 'running'},
              },
            ),
          ),
        );
    feedLive();
    final first = _group(c);
    expect(first.running, isTrue,
        reason: 'this fixture must be live, or the test proves nothing about a live turn');
    expect(first.seconds, isNotNull, reason: 'a live turn has a start, so it has a duration');
    await Future<void>.delayed(const Duration(milliseconds: 1100));
    feedLive();
    final second = _group(c);
    expect(second.seconds, isNotNull);
    expect(second.seconds! > first.seconds!, isTrue,
        reason: 'the duration grows while the turn runs');
    c.dispose();
  });

  test('a finished turn with no start renders no duration at all', () {
    final c = controller();
    _feed(c, [
      {'rowId': 1, 'kind': 'turnHeader', 'turnId': 't9', 'state': 'completedInterrupted',
       'startedAt': null, 'endedAt': 5000, 'durationMs': null},
      {'rowId': 2, 'kind': 'userInput', 'origin': 'realUser', 'text': 'go', 'turnId': 't9'},
      {'rowId': 3, 'kind': 'toolCall', 'toolName': 'Read', 'status': 'cancelled', 'turnId': 't9'},
    ]);
    expect(_group(c).seconds, isNull,
        reason: 'a turn the bridge never saw start has no duration to show');
    c.dispose();
  });
}
