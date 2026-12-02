import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/sidebar/sidebar.dart';

void main() {
  test('JSON-object title collapses to empty (renders taskListUntitled)', () {
    expect(sanitizeSessionTitle('{"tool": "write", "path": "a.txt"}'), isEmpty);
  });
  test('JSON-array title collapses to empty', () {
    expect(sanitizeSessionTitle(' [1, 2, 3] '), isEmpty);
  });
  test('plain titles pass through untouched', () {
    expect(sanitizeSessionTitle('Run with Bash: sleep 60; echo finished'),
        'Run with Bash: sleep 60; echo finished');
    expect(sanitizeSessionTitle(''), '');
  });
  test('truncated JSON-looking text is kept as-is', () {
    expect(sanitizeSessionTitle('{"tool": "write", "path": "a'), '{"tool": "write", "path": "a');
  });
}
