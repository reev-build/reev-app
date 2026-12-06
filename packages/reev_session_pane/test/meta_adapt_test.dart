// The pane's adapter is where meta would be dropped without anything going red:
// the card test builds its row from the wire JSON directly, so it would keep
// passing while the app's own path handed the builder a row with no meta and the
// chip never appeared for a real user. One test per direction of that hop.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_session_pane/reev_session_pane.dart';
import 'package:reev_session_pane/src/widgets/row_view.dart';

void main() {
  test('adaptToolRow carries the row meta into the card row', () {
    const row = ToolCallRow('t1', toolName: 'ListSavedWorkflows', payload: {
      'status': 'success',
      'output': '- deploy (project): ships it.',
      'meta': {
        'workflows': [
          {'name': 'deploy', 'scope': 'project'},
        ],
        'invalid': <Object?>[],
      },
    });
    expect(adaptToolRow(row).meta, {
      'workflows': [
        {'name': 'deploy', 'scope': 'project'},
      ],
      'invalid': <Object?>[],
    });
  });

  test('a non-map meta arrives null and the row survives', () {
    const row = ToolCallRow('t2', toolName: 'ListSavedWorkflows', payload: {
      'status': 'success',
      'meta': 'not a map',
    });
    final adapted = adaptToolRow(row);
    expect(adapted.meta, isNull);
    expect(adapted.toolName, 'ListSavedWorkflows');
    expect(adapted.outputText, isNull);
  });

  test('a row with no meta has none, and nothing is invented', () {
    const row = ToolCallRow('t3', toolName: 'Bash', payload: {
      'status': 'success',
      'input': '{"command":"ls"}',
    });
    expect(adaptToolRow(row).meta, isNull);
  });
}
