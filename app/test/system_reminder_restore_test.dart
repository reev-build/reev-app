import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/screens/state_session_controller.dart';
import 'package:reev_state/reev_state.dart' as rs;

/// A restored conversation replays the stored rows, and the engine stores its
/// `<system-reminder>` block inside a USER row (device: after a force-stop the
/// block came back as a normal user bubble under the real prompt). The pane
/// strips it for its own list, but the host row view is built from these raw
/// wire rows, so the controller has to clean them too.
void main() {
  const reminder = '<system-reminder>\nAvailable agent types\n'
      '- Explore: read-only search agent\n</system-reminder>';

  StateSessionController mounted(List<Map<String, dynamic>> rows) {
    final c = StateSessionController(
      sessionId: 's1',
      loadOlderFn: () async {},
      stopFn: () async {},
    );
    c.update(rs.ConversationState(
      status: rs.ConversationStatus.live,
      snapshot: rs.ConversationSnapshot(
        seq: 1,
        rows: rs.RowsWindow(window: rows, totalCount: rows.length, firstRowId: 1),
        rest: const {'revision': 1},
      ),
    ));
    return c;
  }

  test('a restored user row that is only a reminder is dropped', () {
    final c = mounted([
      {'rowId': 1, 'kind': 'turnHeader', 'turnIndex': 1, 'turnId': 't1'},
      {'rowId': 2, 'kind': 'userInput', 'origin': 'realUser', 'text': 'echo stability-check-1', 'turnId': 't1'},
      {'rowId': 3, 'kind': 'userInput', 'origin': 'realUser', 'text': reminder, 'turnId': 't1'},
    ]);
    // The real prompt stays.
    expect(c.rawRow('2')!['text'], 'echo stability-check-1');
    // The reminder-only row never reaches a renderer.
    expect(c.rawRow('3'), isNull);
    final ids = c.state.value.rows.map((r) => r.id).toList();
    expect(ids, isNot(contains('3')));
  });

  test('a restored user row with a prompt and a block keeps only the prompt', () {
    final c = mounted([
      {'rowId': 1, 'kind': 'turnHeader', 'turnIndex': 1, 'turnId': 't1'},
      {'rowId': 2, 'kind': 'userInput', 'origin': 'realUser', 'text': 'run it\n\n$reminder', 'turnId': 't1'},
      {'rowId': 3, 'kind': 'assistantText', 'text': 'done\n$reminder', 'turnId': 't1'},
    ]);
    expect(c.rawRow('2')!['text'], 'run it');
    expect(c.rawRow('3')!['text'], 'done');
    for (final id in ['2', '3']) {
      expect('${c.rawRow(id)!['text']}'.contains('system-reminder'), isFalse);
    }
  });

  test('rows without a reminder are passed through untouched', () {
    final rows = [
      {'rowId': 1, 'kind': 'userInput', 'origin': 'realUser', 'text': 'plain prompt'},
      {'rowId': 2, 'kind': 'toolCall', 'toolName': 'Bash', 'status': 'success', 'inputText': 'ls'},
    ];
    final c = mounted(rows);
    expect(identical(c.rawRow('1'), rows[0]), isTrue);
    expect(identical(c.rawRow('2'), rows[1]), isTrue);
  });
}
