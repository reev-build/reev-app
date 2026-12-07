import 'package:flutter_test/flutter_test.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

/// Row 100, wire half: the accept payload carries only the questions the user
/// actually answered. A blank question is omitted, never sent as an empty
/// string (reference ElicitationDialog.tsx:276-286). Reverting the helper to
/// "one key per question" makes the first two expectations fail.
void main() {
  test('a blank question is omitted from the answers map', () {
    final content = questionAnswersContent(
      ['Which sign-in method?', 'What should I include?'],
      [
        const QuestionAnswer('q1', ['JWT']),
        const QuestionAnswer('q2', []),
      ],
    );
    expect(content, {'Which sign-in method?': 'JWT'});
  });

  test('an all-blank submission produces an empty answers map', () {
    final content = questionAnswersContent(
      ['Which sign-in method?'],
      const [QuestionAnswer('q1', [])],
    );
    expect(content, isEmpty,
        reason: 'an empty submit is an accept with no answers, not a decline');
  });

  test('typed other text wins over selected options', () {
    final content = questionAnswersContent(
      ['Which sign-in method?'],
      const [QuestionAnswer('q1', ['JWT'], otherText: 'device code')],
    );
    expect(content, {'Which sign-in method?': 'device code'});
  });

  test('multiple choices join with a comma', () {
    final content = questionAnswersContent(
      ['What should I include?'],
      const [QuestionAnswer('q1', ['Tests', 'Docs'])],
    );
    expect(content, {'What should I include?': 'Tests, Docs'});
  });
}
