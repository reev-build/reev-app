import 'package:flutter_test/flutter_test.dart';
import 'package:reev_timeline_rows/reev_timeline_rows.dart';

void main() {
  // Every status the engine can put on a goal must have a row string. `enumLabel` falls back to the raw
  // wire value, so a missing entry draws the token itself on the row - "budget_limited" where a person
  // should read a state. The statuses here are the ones the engine emits (engine/ops.rs goal.updated).
  const statuses = ['active', 'paused', 'budget_limited', 'complete'];
  for (final s in statuses) {
    test('chat.row.goal.$s is a state word in both locales', () {
      expect(ReevRowStrings.en.enumLabel('chat.row.goal.$s', s), isNot(s), reason: 'English');
      expect(ReevRowStrings.ar.enumLabel('chat.row.goal.$s', s), isNot(s), reason: 'Arabic');
    });
  }
}
