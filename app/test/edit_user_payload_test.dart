// Editing a sent message: what the app puts on the wire.
//
// The host truncates the conversation at the edited message and reruns it, and
// the payload decides what happens to the files the turn changed. Two rules
// that are easy to get wrong and silent when wrong:
//   - workspaceMode is always sent, so the host never guesses between
//     "preserve" and "rewind" on our behalf;
//   - attachments and conversationQuotes are always sent, because on the host
//     an explicit [] means "removed them all" and an omitted field means
//     "unchanged" - so omitting them silently keeps an attachment the user
//     deleted in the editor.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/screens/state_session_controller.dart';

void main() {
  const att = [
    {'kind': 'image', 'path': 'a.png'}
  ];
  const quote = [
    {'text': 'quoted'}
  ];

  test('text alone submits', () {
    expect(editUserCanSubmit('hello', attachments: const [], conversationQuotes: const []),
        isTrue);
  });

  test('empty text submits only with attachments or quotes', () {
    expect(editUserCanSubmit('', attachments: att, conversationQuotes: const []),
        isTrue);
    expect(editUserCanSubmit('', attachments: const [], conversationQuotes: quote),
        isTrue);
    expect(editUserCanSubmit('   ', attachments: const [], conversationQuotes: const []),
        isFalse, reason: 'an empty edit would rerun the turn for the same answer');
  });

  test('payload always carries workspaceMode and the two lists', () {
    final p = editUserQueryPayload(
      rowId: 'r1',
      entityId: 'e1',
      newText: 'hello',
      workspaceMode: 'rewind',
      attachments: const [],
      conversationQuotes: const [],
    );
    expect(p['workspaceMode'], 'rewind');
    expect(p.containsKey('attachments'), isTrue);
    expect(p['attachments'], isEmpty);
    expect(p.containsKey('conversationQuotes'), isTrue);
    expect(p['conversationQuotes'], isEmpty);
    expect(p['target'], {'rowId': 'r1', 'entityId': 'e1'});
    expect(p['newText'], 'hello');
  });

  test('preserve is passed through as given, never omitted', () {
    final p = editUserQueryPayload(
      rowId: 'r1',
      entityId: 'e1',
      newText: '',
      workspaceMode: 'preserve',
      attachments: att,
      conversationQuotes: quote,
    );
    expect(p['workspaceMode'], 'preserve');
    expect(p['attachments'], att);
    expect(p['conversationQuotes'], quote);
  });
}
