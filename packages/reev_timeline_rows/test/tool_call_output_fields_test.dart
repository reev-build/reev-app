// A tool call row carries more than its text: where the full output lives,
// whether the text is only a tail, and which background work it belongs to.
// The work id and the tool call id are different id spaces, so a test that
// cannot tell them apart is not testing the keying.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_timeline_rows/reev_timeline_rows.dart';

void main() {
  test('the payload gives the text, the full-file path and the cut flag', () {
    final v = ToolCallView({
      'rowId': 7,
      'kind': 'toolCall',
      'toolName': 'bash',
      'status': 'success',
      'toolCallId': 'tc1',
      'workId': 'w1',
      'output': {
        'kind': 'bash_output',
        'text': 'line one\nline two',
        'truncated': true,
        'outputPath': '/tmp/reev/w1.log',
      },
    });
    expect(v.outputText, 'line one\nline two');
    expect(v.outputPath, '/tmp/reev/w1.log');
    expect(v.truncated, isTrue);
    expect(v.workId, 'w1');
    expect(v.toolCallId, 'tc1');
    expect(v.workId, isNot(v.toolCallId),
        reason: 'a fixture where these match cannot test the keying');
  });

  test('a plain string output has no path and is not cut', () {
    final v = ToolCallView({
      'rowId': 8,
      'kind': 'toolCall',
      'toolName': 'bash',
      'output': 'just text',
    });
    expect(v.outputText, 'just text');
    expect(v.outputPath, isNull);
    expect(v.truncated, isFalse);
  });

  test('the fields are read from the row too, not only the output map', () {
    final v = ToolCallView({
      'rowId': 9,
      'kind': 'toolCall',
      'toolName': 'bash',
      'outputPath': '/tmp/y.log',
      'truncated': true,
    });
    expect(v.outputPath, '/tmp/y.log');
    expect(v.truncated, isTrue);
  });

  test('an empty path is treated as no path', () {
    final v = ToolCallView({
      'rowId': 10,
      'kind': 'toolCall',
      'toolName': 'bash',
      'output': {'text': 'x', 'outputPath': ''},
    });
    expect(v.outputPath, isNull);
  });

  test('a row with no work id yields null, not the empty string', () {
    final v = ToolCallView({
      'rowId': 11,
      'kind': 'toolCall',
      'toolName': 'read',
      'toolCallId': 'tc2',
    });
    expect(v.workId, isNull, reason: 'a missing work id must be null');
    expect(v.workId, isNot(''));
    expect(v.toolCallId, 'tc2');
  });

  test('a row with neither id yields null for both', () {
    final v = ToolCallView({'rowId': 12, 'kind': 'toolCall', 'toolName': 'read'});
    expect(v.workId, isNull);
    expect(v.toolCallId, isNull);
    expect(v.toolCallId, isNot(''));
  });

  test('an empty-string work id is absent, not a work named nothing', () {
    final v = ToolCallView({
      'rowId': 13,
      'kind': 'toolCall',
      'toolName': 'bash',
      'workId': '',
    });
    expect(v.workId, isNull);
  });
}
