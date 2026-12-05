// Attachment display names on a user row.
//
// Reference rows carry `fileName`; older payloads carry `filename`, `name` or
// `displayName`. Reading only the lower-case spellings made a real attachment
// render as the literal word "attachment", which is invisible as a bug: the
// chip is there, the name is wrong.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_timeline_rows/reev_timeline_rows.dart';

List<String> _names(List<Map<String, dynamic>> attachments) =>
    UserInputView({
      'rowId': 1,
      'kind': 'userInput',
      'origin': 'realUser',
      'text': 'hi',
      'attachments': attachments,
    }).attachments;

void main() {
  test('the reference spelling, fileName, is read', () {
    expect(_names([{'fileName': 'login.dart'}]), ['login.dart']);
  });

  test('the older spellings are read too', () {
    expect(_names([{'filename': 'a.dart'}]), ['a.dart']);
    expect(_names([{'name': 'b.pdf'}]), ['b.pdf']);
    expect(_names([{'displayName': 'c.png'}]), ['c.png']);
  });

  test('fileName wins when a payload carries more than one spelling', () {
    expect(_names([
      {'fileName': 'canonical.dart', 'filename': 'old.dart', 'name': 'older.dart'},
    ]), ['canonical.dart']);
  });

  test('an empty or missing name falls back to the word attachment', () {
    expect(_names([{}]), ['attachment']);
    expect(_names([{'fileName': ''}]), ['attachment']);
  });

  test('a row with no attachments has none', () {
    expect(_names([]), isEmpty);
  });
}
