// What the controller tells the pane about how a turn ended. The pane's open
// rule reads these two fields, and nothing set them before: a failed or
// interrupted turn folded exactly like a clean one, and a turn whose only
// content is tool work folded to a bare "Worked for" line with nothing under
// it. Both are decisions the controller makes, so both are asserted here.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/screens/state_session_controller.dart';
import 'package:reev_session_pane/reev_session_pane.dart';
import 'package:reev_state/reev_state.dart';

StateSessionController controller() => StateSessionController(
      sessionId: 's1',
      loadOlderFn: () async {},
      stopFn: () async {},
    );

void _feed(StateSessionController c, List<Row> rows, {bool canStop = false}) =>
    c.update(
      ConversationState(
        status: ConversationStatus.live,
        snapshot: ConversationSnapshot(
          seq: 1,
          rows: RowsWindow(window: rows, totalCount: rows.length),
          rest: {
            'control': {'canStop': canStop},
          },
        ),
      ),
    );

WorkedForRow _group(StateSessionController c) =>
    c.state.value.rows.whereType<WorkedForRow>().single;

List<Row> _turn(String headerState, {List<Row> extra = const []}) => [
      {'rowId': 1, 'kind': 'turnHeader', 'turnId': 't1', 'state': headerState},
      {
        'rowId': 2,
        'kind': 'userInput',
        'origin': 'realUser',
        'text': 'go',
        'turnId': 't1'
      },
      {
        'rowId': 3,
        'kind': 'toolCall',
        'toolName': 'Read',
        'status': 'success',
        'turnId': 't1'
      },
      ...extra,
    ];

void main() {
  test('a failed turn carries failed', () {
    final c = controller();
    _feed(c, _turn('failed'));
    expect(_group(c).end, WorkedTurnEnd.failed);
    c.dispose();
  });

  test('an interrupted turn carries interrupted', () {
    final c = controller();
    _feed(c, _turn('completedInterrupted'));
    expect(_group(c).end, WorkedTurnEnd.interrupted);
    c.dispose();
  });

  test('a clean turn carries completed', () {
    final c = controller();
    _feed(c, _turn('completedSuccess'));
    expect(_group(c).end, WorkedTurnEnd.completed);
    c.dispose();
  });

  test('a turn with no answer outside the group is not answered', () {
    final c = controller();
    _feed(c, _turn('completedSuccess'));
    expect(_group(c).answered, isFalse,
        reason: 'the group is all the user has of this turn');
    c.dispose();
  });

  test('a turn whose final answer renders outside is answered', () {
    final c = controller();
    _feed(c, _turn('completedSuccess', extra: [
      {
        'rowId': 4,
        'kind': 'assistantText',
        'text': 'done',
        'turnId': 't1',
        'state': 'complete'
      },
    ]));
    expect(_group(c).answered, isTrue);
    c.dispose();
  });

  test('a still-streaming answer does not count as answered', () {
    final c = controller();
    // The production shape of a streaming answer: the turn is live (header
    // open, canStop set). A closed header with a still-streaming answer
    // never comes off the wire - close_open settles text rows before the
    // header closes - and the controller now settles such rows itself.
    _feed(c, _turn('running', extra: [
      {
        'rowId': 4,
        'kind': 'assistantText',
        'text': 'draft',
        'turnId': 't1',
        'state': 'streaming'
      },
    ]), canStop: true);
    expect(_group(c).answered, isFalse);
    c.dispose();
  });
}
