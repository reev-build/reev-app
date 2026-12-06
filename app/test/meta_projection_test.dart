// The wire row becomes the pane payload here. If this projection does not carry
// meta, every other test still passes and the chip simply never appears in the
// app: the card's builder reads null, which is a state it is required to handle.
// So the key is asserted where it is copied, not only where it is read.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/screens/state_session_controller.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

void main() {
  test('skeleton carries a settled tool row meta into the pane payload', () {
    final r = StateSessionController.skeleton({
      'rowId': 7,
      'kind': 'toolCall',
      'toolName': 'ListSavedWorkflows',
      'status': 'success',
      'output': '- deploy (project): ships it.',
      'meta': {
        'workflows': [
          {'name': 'deploy'},
        ],
      },
    });
    expect(r, isA<ToolCallRow>());
    expect((r as ToolCallRow).payload['meta'], {
      'workflows': [
        {'name': 'deploy'},
      ],
    });
  });

  test('a row with no meta carries no meta key at all', () {
    final r = StateSessionController.skeleton({
      'rowId': 8,
      'kind': 'toolCall',
      'toolName': 'Bash',
      'status': 'success',
    }) as ToolCallRow;
    expect(r.payload.containsKey('meta'), isFalse);
  });
}
