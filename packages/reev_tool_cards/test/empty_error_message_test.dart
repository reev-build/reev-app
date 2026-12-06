// The host writes error.message "" when a failed call's content was empty.
// `errorMessage ?? resultText` stops at "" and leaves the card blank while the
// output text sits behind it, so an empty message must count as absent.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';

ToolCallRow failed(String message, {String? out}) =>
    ToolCallRow.fromJson(<String, Object?>{
      'toolCallId': 't1',
      'toolName': 'Bash',
      'status': 'error',
      'input': {'command': 'ls /tmp/x'},
      'error': {'code': 'tool.failed', 'message': message},
      if (out != null) 'output': {'text': out},
    });

void main() {
  final reg = ToolRendererRegistry();
  const ctx = ToolContext(workspacePath: '/ws');

  test('an empty error message is no message', () {
    final r = failed('', out: 'real output');
    expect(r.errorMessage, isNull);
    expect(reg.build(r, ctx).errorText, 'real output');
  });

  test('a real error message still wins over the output', () {
    final r = failed('ls: nope', out: 'other');
    expect(r.errorMessage, 'ls: nope');
    expect(reg.build(r, ctx).errorText, 'ls: nope');
  });
}
