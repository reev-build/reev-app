// A failed turn keeps an assistant row above the retry.
//
// The bridge deletes the engine's failed assistant row and flags the user's own
// message instead, so the transcript read "go / [your message, Failed]" with
// nothing above it. The reference keeps the failed assistant row and puts Retry
// in its own action row, so the host rebuilds that row from the failure itself.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/screens/state_session_controller.dart';
import 'package:reev_session_pane/reev_session_pane.dart';
import 'package:reev_state/reev_state.dart';

StateSessionController controller() => StateSessionController(
      sessionId: 's1',
      loadOlderFn: () async {},
      stopFn: () async {},
    );

void _feed(
        StateSessionController c, List<Row> rows, Map<String, dynamic> control) =>
    c.update(ConversationState(
      status: ConversationStatus.live,
      snapshot: ConversationSnapshot(
        seq: 1,
        rows: RowsWindow(window: rows, totalCount: rows.length),
        rest: {'control': control},
      ),
    ));

const _failed = {
  'phase': 'error',
  'canStop': false,
  'lastError': {'kind': 'auth', 'message': 'sign in again', 'turnId': 't1'},
};

List<Row> _rows({bool withTools = true}) => [
      {'rowId': 1, 'kind': 'turnHeader', 'turnId': 't1', 'state': 'failed'},
      {
        'rowId': 2,
        'kind': 'userInput',
        'origin': 'realUser',
        'text': 'go',
        'turnId': 't1'
      },
      if (withTools)
        {
          'rowId': 3,
          'kind': 'toolCall',
          'toolName': 'Read',
          'status': 'success',
          'turnId': 't1'
        },
    ];

void main() {
  test('a failed turn gets an assistant row carrying the failure', () {
    final c = controller();
    _feed(c, _rows(), _failed);
    final rows = c.state.value.rows;
    final failed = rows.whereType<AssistantTextRow>().single;
    expect(failed.state, AssistantTextState.failed);
    expect(failed.markdown, 'sign in again');
    expect(failed.id, 'failed:t1');
    c.dispose();
  });

  test('the failed row sits after the turn work group, not before it', () {
    final c = controller();
    _feed(c, _rows(), _failed);
    final ids = c.state.value.rows.map((r) => r.id).toList();
    expect(ids.indexOf('failed:t1'), greaterThan(ids.indexOf('worked:t1')),
        reason: 'the group is the turn work; the failure is what ended it');
    c.dispose();
  });

  test('with no work group the row sits under the user message', () {
    final c = controller();
    _feed(c, _rows(withTools: false), _failed);
    final ids = c.state.value.rows.map((r) => r.id).toList();
    expect(ids, ['2', 'failed:t1']);
    c.dispose();
  });

  test('a healthy session has no failed row', () {
    final c = controller();
    _feed(c, _rows(), {'phase': 'running', 'canStop': true});
    expect(c.state.value.rows.whereType<AssistantTextRow>(), isEmpty);
    c.dispose();
  });

  test('a turn the user stopped is not a failure and gets no row', () {
    final c = controller();
    _feed(c, _rows(), {
      'phase': 'error',
      'canStop': false,
      'lastError': {'kind': 'cancelled', 'message': 'stopped', 'turnId': 't1'},
    });
    expect(c.state.value.rows.whereType<AssistantTextRow>(), isEmpty);
    c.dispose();
  });
}
