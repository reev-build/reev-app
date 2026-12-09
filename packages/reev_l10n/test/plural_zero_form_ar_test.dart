import 'package:flutter_test/flutter_test.dart';
import 'package:reev_l10n/gen/app_localizations_ar.dart';

/// The tool-call feedback count's zero form is the string a reader sees when a
/// run produced no notes. Its sibling counts (questions, artifacts) say لا plus
/// the plural for zero, and this one said "0 ملاحظة" because the table had been
/// aligned to the catalog rather than the catalog to the table.
void main() {
  test('the zero form of the feedback count says there are no notes', () {
    final ar = ReevL10nAr();
    expect(ar.chatToolCallWorkflowFeedbackCount(0), 'لا ملاحظات');
  });

  test('the counted forms still carry the number', () {
    final ar = ReevL10nAr();
    expect(ar.chatToolCallWorkflowFeedbackCount(3), contains('3'));
    expect(ar.chatToolCallWorkflowFeedbackCount(11), contains('11'));
  });
}
