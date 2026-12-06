// A row rebuilds when its payload fingerprint changes. The fingerprint exists
// so a rebuilt map does not cost a full comparison, which means any value a
// surface RENDERS from the payload has to be in it - otherwise the value is
// read once and never again.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

ToolCallRow row(Map<String, Object?> payload) =>
    ToolCallRow('tc1', toolName: 'bash', running: true, payload: payload);

void main() {
  test('a path arriving alone makes the row unequal, so the pane rebuilds', () {
    final before = row({'output': 'x', 'status': 'running'});
    final after = row({
      'output': 'x',
      'status': 'running',
      'outputPath': '/tmp/w1.log',
    });
    expect(before == after, isFalse,
        reason: 'the path changed and nothing else did');
  });

  test('the cut flag arriving alone makes the row unequal', () {
    final before = row({'output': 'x'});
    final after = row({'output': 'x', 'truncated': true});
    expect(before == after, isFalse);
  });

  test('a rebuild with neither value changed still compares equal', () {
    // The mirror case: if this ever fails, something was added to the
    // fingerprint that does not need to be there and every delta will rebuild
    // every row.
    final a = row({'output': 'x', 'status': 'running'});
    final b = row({'output': 'x', 'status': 'running'});
    expect(a == b, isTrue);
    expect(a.hashCode, b.hashCode);
  });

  test('an unchanged path does not make an otherwise equal row unequal', () {
    final a = row({'output': 'x', 'outputPath': '/tmp/w1.log'});
    final b = row({'output': 'x', 'outputPath': '/tmp/w1.log'});
    expect(a == b, isTrue);
  });
}
