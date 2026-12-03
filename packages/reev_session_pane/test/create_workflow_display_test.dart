import 'package:flutter_test/flutter_test.dart';
import 'package:reev_session_pane/src/logic/create_workflow_display.dart';

void main() {
  test('fallback errorCount excludes 9099 notice entries', () {
    final d = parseCreateWorkflowDisplay({
      'kind': 'create_workflow',
      'ok': false,
      'diagnostics': [
        {'line': 3, 'column': 1, 'code': 2304, 'message': 'real error'},
        {'line': 9, 'column': 2, 'code': 9099, 'message': 'notice'},
        {'line': 12, 'column': 1, 'message': 'no code counts'},
      ],
    });
    expect(d, isNotNull);
    expect(d!.diagnostics, hasLength(3));
    expect(d.errorCount, 2);
  });

  test('explicit errorCount wins over the fallback', () {
    final d = parseCreateWorkflowDisplay({
      'kind': 'create_workflow',
      'ok': false,
      'errorCount': 7,
      'diagnostics': [
        {'line': 1, 'column': 1, 'code': 9099, 'message': 'notice'},
      ],
    });
    expect(d!.errorCount, 7);
  });
}
