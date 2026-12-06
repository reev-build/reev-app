// An Agent tool call and the child session it launched, joined on the
// engine's own pairing key (subagents.running[].parentToolCallId), never on a
// title and never on spawn order.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/screens/state_session_controller.dart';
import 'package:reev_state/reev_state.dart';

StateSessionController controller() => StateSessionController(
      sessionId: 's1',
      loadOlderFn: () async {},
      stopFn: () async {},
    );

ConversationState stateWith(List<Row> rows, {Map<String, dynamic> rest = const {}}) =>
    ConversationState(
      status: ConversationStatus.live,
      snapshot: ConversationSnapshot(
        seq: 1,
        rows: RowsWindow(window: rows, totalCount: rows.length),
        rest: {
          'control': {'canStop': true},
          ...rest,
        },
      ),
    );

Map<String, dynamic> subagents(List<Map<String, dynamic>> running) => {
      'subagents': {
        'revision': 1,
        'childSessionIds': [for (final a in running) a['childSessionId']],
        'running': running,
        'endedTotal': 0,
      },
    };

void main() {
  test('the Agent call that launched the child carries its childSessionId', () {
    final c = controller();
    c.update(stateWith([
      {'rowId': 1, 'kind': 'turnHeader', 'turnId': 't1'},
      {
        'rowId': 2,
        'kind': 'toolCall',
        'toolName': 'Agent',
        'toolCallId': 'tc1',
        'status': 'running',
        'turnId': 't1',
      },
      // A second call in the same turn is not the parent of anything.
      {
        'rowId': 3,
        'kind': 'toolCall',
        'toolName': 'Read',
        'toolCallId': 'tc2',
        'status': 'success',
        'turnId': 't1',
      },
    ], rest: subagents([
      {
        'childSessionId': 'cs1',
        'parentToolCallId': 'tc1',
        'subagentType': 'Explore',
      }
    ])));
    expect(c.rawRow('2')?['childSessionId'], 'cs1');
    expect(c.rawRow('3')?.containsKey('childSessionId'), isFalse);
    c.dispose();
  });

  test('a child with no pairing key annotates nothing', () {
    final c = controller();
    c.update(stateWith([
      {'rowId': 1, 'kind': 'turnHeader', 'turnId': 't1'},
      {
        'rowId': 2,
        'kind': 'toolCall',
        'toolName': 'Agent',
        'toolCallId': 'tc1',
        'status': 'running',
        'turnId': 't1',
      },
    ], rest: subagents([
      {'childSessionId': 'cs1', 'subagentType': 'Explore'}
    ])));
    // Same title-shaped data, no key: no join, no action.
    expect(c.rawRow('2')?.containsKey('childSessionId'), isFalse);
    c.dispose();
  });

  test('the pairing key wins over order: the second child pairs with the second call', () {
    final c = controller();
    c.update(stateWith([
      {'rowId': 1, 'kind': 'turnHeader', 'turnId': 't1'},
      {
        'rowId': 2,
        'kind': 'toolCall',
        'toolName': 'Agent',
        'toolCallId': 'tcA',
        'status': 'running',
        'turnId': 't1',
      },
      {
        'rowId': 3,
        'kind': 'toolCall',
        'toolName': 'Agent',
        'toolCallId': 'tcB',
        'status': 'running',
        'turnId': 't1',
      },
    ], rest: subagents([
      {'childSessionId': 'csB', 'parentToolCallId': 'tcB'},
      {'childSessionId': 'csA', 'parentToolCallId': 'tcA'},
    ])));
    expect(c.rawRow('2')?['childSessionId'], 'csA');
    expect(c.rawRow('3')?['childSessionId'], 'csB');
    c.dispose();
  });
}
