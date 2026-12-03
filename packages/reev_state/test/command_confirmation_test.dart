// The shared confirmation sets: what a snapshot proves about a command id.
import 'package:test/test.dart';
import 'package:reev_state/reev_state.dart';

ConversationSnapshot snap({
  List<Map<String, dynamic>> pending = const [],
  List<Map<String, dynamic>> queue = const [],
  List<Map<String, dynamic>> rows = const [],
}) =>
    ConversationSnapshot(
      seq: 1,
      rows: RowsWindow(window: rows, totalCount: rows.length, firstRowId: 1),
      rest: {'pendingCommands': pending, 'queue': {'items': queue}},
    );

void main() {
  test('a command still pending on the server is accounted for', () {
    final c = commandConfirmation(snap(pending: [
      {'commandId': 'c1'}
    ]));
    expect(c.acked, contains('c1'));
    expect(c.inputIds, isEmpty);
  });

  test('a queued item accounts for its source command', () {
    final c = commandConfirmation(snap(queue: [
      {'queueItemId': 'q1', 'sourceCommandId': 'c2'}
    ]));
    expect(c.inputIds, contains('c2'));
    expect(c.acked, isEmpty);
  });

  test('a real user row accounts for its command, a synthetic one only acks', () {
    final c = commandConfirmation(snap(rows: [
      {'rowId': 1, 'kind': 'userInput', 'origin': 'realUser', 'sourceCommandId': 'c3'},
      {'rowId': 2, 'kind': 'userInput', 'origin': 'synthetic', 'sourceCommandId': 'c4'},
    ]));
    expect(c.inputIds, contains('c3'));
    expect(c.inputIds, isNot(contains('c4')));
    expect(c.acked, containsAll(['c3', 'c4']));
  });

  test('an unknown command appears in neither set', () {
    final c = commandConfirmation(snap());
    expect(c.acked, isEmpty);
    expect(c.inputIds, isEmpty);
  });
}
