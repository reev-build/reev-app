// Which row may offer the pencil.
//
// The host truncates at the edited message and refuses any target that is not
// the latest real user query, so the affordance has to be exactly as narrow:
// the newest realUser userInput row and nothing else. Background and goal
// context arrive as user rows too, and editing one of those would rewrite a
// turn the user never wrote.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/screens/state_session_controller.dart';

Map<String, Map<String, dynamic>> _rows(List<Map<String, dynamic>> rows) => {
      for (var i = 0; i < rows.length; i++) '${i + 1}': rows[i],
    };

void main() {
  test('the newest real user message is the editable one', () {
    final raw = _rows([
      {'kind': 'userInput', 'origin': 'realUser', 'text': 'one', 'turnId': 't1'},
      {'kind': 'assistantText', 'text': 'a'},
      {'kind': 'userInput', 'origin': 'realUser', 'text': 'two', 'turnId': 't2'},
      {'kind': 'toolCall', 'toolName': 'Bash'},
    ]);
    expect(newestRealUserRowId(raw), '3');
  });

  test('an older user message is not editable once a newer one exists', () {
    final raw = _rows([
      {'kind': 'userInput', 'origin': 'realUser', 'text': 'one', 'turnId': 't1'},
      {'kind': 'userInput', 'origin': 'realUser', 'text': 'two', 'turnId': 't2'},
    ]);
    expect(newestRealUserRowId(raw), '2');
    expect(newestRealUserRowId(raw), isNot('1'));
  });

  test('background and goal rows are never editable', () {
    final raw = _rows([
      {'kind': 'userInput', 'origin': 'realUser', 'text': 'mine', 'turnId': 't1'},
      {'kind': 'userInput', 'origin': 'background', 'text': 'ctx'},
      {'kind': 'userInput', 'origin': 'goal', 'text': 'goal'},
    ]);
    expect(newestRealUserRowId(raw), '1');
  });

  test('a turn-scoped lookup stays inside its turn', () {
    final raw = _rows([
      {'kind': 'userInput', 'origin': 'realUser', 'text': 'one', 'turnId': 't1'},
      {'kind': 'userInput', 'origin': 'realUser', 'text': 'two', 'turnId': 't2'},
    ]);
    expect(newestRealUserRowId(raw, turnId: 't1'), '1');
    expect(newestRealUserRowId(raw, turnId: 't9'), isNull);
  });

  test('no user row means no pencil', () {
    expect(newestRealUserRowId(_rows([{'kind': 'assistantText', 'text': 'hi'}])),
        isNull);
  });
}
