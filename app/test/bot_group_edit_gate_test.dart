// The edit gate against bot-group batches.
//
// The pencil may appear on the newest real user row and nowhere else. A row
// that came out of a Feishu/Lark batch is refused even when it is the newest,
// because the host replaces the whole batch: editing one message in it would
// rewrite messages the user did not touch.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/screens/state_session_controller.dart';

Map<String, Map<String, dynamic>> _rows(List<Map<String, dynamic>> rows) => {
      for (var i = 0; i < rows.length; i++) '${i + 1}': rows[i],
    };

Map<String, dynamic> _user(String text, {bool batch = false}) => {
      'kind': 'userInput',
      'origin': 'realUser',
      'text': text,
      if (batch) 'botGroupBatch': true,
    };

const _assistant = {'kind': 'assistantText', 'text': 'a'};

void main() {
  test('the newest plain user row is editable', () {
    final raw = _rows([_user('one'), _assistant, _user('two')]);
    expect(editableUserRowIdIn(raw), '3');
  });

  test('a batch row is never editable, even as the newest', () {
    final raw = _rows([_user('one'), _assistant, _user('batch', batch: true)]);
    expect(editableUserRowIdIn(raw), isNull);
  });

  test('an older plain row does not become editable behind a batch', () {
    final raw = _rows([
      _user('one'),
      _assistant,
      _user('batch', batch: true),
      _assistant,
    ]);
    expect(editableUserRowIdIn(raw), isNull);
  });

  test('background user rows are still not editable', () {
    final raw = _rows([
      _user('one'),
      {'kind': 'userInput', 'origin': 'background', 'text': 'ctx'},
    ]);
    expect(editableUserRowIdIn(raw), '1');
  });

  test('no user row at all means no pencil', () {
    expect(editableUserRowIdIn(_rows([_assistant])), isNull);
    expect(editableUserRowIdIn(const {}), isNull);
  });
}
