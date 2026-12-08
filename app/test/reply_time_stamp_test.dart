// The transcript draws a reply's time from `createdAt`
// (reev_timeline_rows views.dart:107 -> replyTimeLabel, message_rows.dart:460),
// and the wire never sends one for assistant rows. The host stamps the moment
// it first saw the row, and that time is stable from then on.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/screens/state_session_controller.dart';

void main() {
  test('a reply with no wire time gets the client first-seen time', () {
    final seen = <String, int>{};
    final rows = <Map<String, dynamic>>[
      {'rowId': 'a1', 'kind': 'assistantText', 'text': 'hi'},
      {'rowId': 'u1', 'kind': 'userInput', 'text': 'q'},
    ];

    final out = stampReplyTimes(rows, seen, 1000);
    expect(out[0]['createdAt'], 1000);
    // Only replies carry a time; a user row is left exactly as it came.
    expect(out[1].containsKey('createdAt'), isFalse);
    // The input maps are copied, never mutated: the wire row is not ours.
    expect(rows[0].containsKey('createdAt'), isFalse);
  });

  test('a later update cannot move a reply time', () {
    final seen = <String, int>{};
    final rows = <Map<String, dynamic>>[
      {'rowId': 'a1', 'kind': 'assistantText', 'text': 'hi'},
    ];
    expect(stampReplyTimes(rows, seen, 1000)[0]['createdAt'], 1000);
    // Same row, seen again four seconds later, still says the first time.
    expect(stampReplyTimes(rows, seen, 5000)[0]['createdAt'], 1000);
  });

  test('a time from the wire wins over the client clock', () {
    final seen = <String, int>{};
    final rows = <Map<String, dynamic>>[
      {'rowId': 'a1', 'kind': 'assistantText', 'createdAt': 42},
    ];
    expect(stampReplyTimes(rows, seen, 9000)[0]['createdAt'], 42);
    // and nothing was recorded for it
    expect(seen.containsKey('a1'), isFalse);
  });
}
