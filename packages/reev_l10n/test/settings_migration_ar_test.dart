import 'package:flutter_test/flutter_test.dart';
import 'package:reev_l10n/gen/app_localizations_ar.dart';

/// Four settingsMigration strings a reader sees on screen, pinned with the rule
/// each one satisfies. Two were singular headings over plural lists, one was a
/// malformed passive on the line that reports what an import did, and one
/// translated "minimal" as دنيا, which reads as worldly before it reads as
/// small.
void main() {
  final ar = ReevL10nAr();

  test('headings over lists are plural', () {
    // The count block beside these says مرشحات and مرشحتان, and the sibling
    // heading says الإخفاقات.
    expect(ar.settingsMigrationCandidatesTitle, 'المرشحات');
    expect(ar.settingsMigrationSkippedTitle, 'المتخطّيات');
  });

  test('the result line reports skipping in a form that parses', () {
    final line = ar.settingsMigrationResultSummary('1', '3', '2');
    expect(line, isNot(contains('وتُخطي')));
    expect(line, contains('تم تخطي'));
  });

  test('minimal means small, not worldly', () {
    final notice = ar.settingsMigrationNoticeDescription;
    expect(notice, isNot(contains('دنيا')));
    expect(notice, contains('مصغّرة'));
  });
}
