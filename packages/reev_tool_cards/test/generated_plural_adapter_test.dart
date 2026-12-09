import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';

void main() {
  const arabic = ToolStrings('ar');
  const english = ToolStrings('en');

  for (final count in [0, 1, 2, 3, 11, 100]) {
    test('Arabic $count uses the generated invalid-file and step messages', () {
      final catalog = lookupReevL10n(const Locale('ar'));
      expect(arabic.workflowInvalidFiles(count),
          catalog.chatToolCallWorkflowListInvalid(count));
      expect(arabic.workflowSteps(count, 'done-7'),
          catalog.chatToolCallWorkflowCardSteps(count, 'done-7'));
    });
  }
  for (final count in [1, 2]) {
    test('English $count uses the generated invalid-file and step messages', () {
      final catalog = lookupReevL10n(const Locale('en'));
      expect(english.workflowInvalidFiles(count),
          catalog.chatToolCallWorkflowListInvalid(count));
      expect(english.workflowSteps(count, 'done-7'),
          catalog.chatToolCallWorkflowCardSteps(count, 'done-7'));
    });
  }

  test('Arabic invalid-file outputs distinguish all six categories', () {
    final outputs = [
      for (final count in [0, 1, 2, 3, 11, 100])
        arabic.workflowInvalidFiles(count),
    ];
    expect(outputs.toSet(), hasLength(6));
    expect(arabic.workflowInvalidFiles(0), 'لا ملفات تعذّرت قراءتها');
    expect(arabic.workflowInvalidFiles(1), 'تعذّرت قراءة ملف واحد');
    expect(arabic.workflowInvalidFiles(2), 'تعذّرت قراءة ملفين');
    expect(arabic.workflowInvalidFiles(3), 'تعذّرت قراءة 3 ملفات');
    expect(arabic.workflowInvalidFiles(11), 'تعذّرت قراءة 11 ملفًا');
    expect(arabic.workflowInvalidFiles(100), 'تعذّرت قراءة 100 ملف');
  });

  test('English one and other remain distinct', () {
    expect(english.workflowInvalidFiles(1), '1 file could not be read');
    expect(english.workflowInvalidFiles(2), '2 files could not be read');
    expect(english.workflowSteps(1, '7'), '7/1 step');
    expect(english.workflowSteps(2, '7'), '7/2 steps');
  });

  test('unsupported locales retain the flat catalog English fallback', () {
    expect(const ToolStrings('fr').workflowInvalidFiles(2),
        english.workflowInvalidFiles(2));
  });

  // The third counted surface on the workflow card: the compiler-feedback
  // count in the body and the "N to fix" status label. Both used to be flat
  // two-form pairs, which rendered "2 ملاحظة" where Arabic has its own dual
  // form, and "واحد للإصلاح" where the catalog keeps the numeral.
  test('Arabic feedback counts select the catalog\'s six categories', () {
    expect(arabic.workflowFeedbackCount(0), 'لا ملاحظات');
    expect(arabic.workflowFeedbackCount(1), 'ملاحظة واحدة');
    expect(arabic.workflowFeedbackCount(2), 'ملاحظتان');
    expect(arabic.workflowFeedbackCount(3), '3 ملاحظات');
    expect(arabic.workflowFeedbackCount(11), '11 ملاحظة');
    expect(arabic.workflowFeedbackCount(100), '100 ملاحظة');
  });

  test('English feedback counts keep one and other distinct', () {
    expect(english.workflowFeedbackCount(1), '1 note');
    expect(english.workflowFeedbackCount(2), '2 notes');
  });

  test('the to-fix label carries the numeral in both languages', () {
    expect(arabic.workflowToFix(1), '1 للإصلاح');
    expect(arabic.workflowToFix(2), '2 للإصلاح');
    expect(english.workflowToFix(1), '1 to fix');
    expect(english.workflowToFix(2), '2 to fix');
  });

  test('both counted surfaces are the generated catalog\'s own text', () {
    final ar = lookupReevL10n(const Locale('ar'));
    final en = lookupReevL10n(const Locale('en'));
    for (final count in [0, 1, 2, 3, 11, 100]) {
      expect(arabic.workflowFeedbackCount(count),
          ar.chatToolCallWorkflowFeedbackCount(count));
      expect(arabic.workflowToFix(count), ar.chatToolCallWorkflowToFix(count));
      expect(english.workflowFeedbackCount(count),
          en.chatToolCallWorkflowFeedbackCount(count));
      expect(english.workflowToFix(count), en.chatToolCallWorkflowToFix(count));
    }
  });

  test('the workflow card no longer carries a flat two-form count pair', () {
    for (final locale in ['en', 'ar']) {
      final keys = ToolStrings.keysFor(locale);
      for (final gone in [
        'wfCount',
        'wfCountOne',
        'wfToFix',
        'wfToFixOne',
      ]) {
        expect(keys, isNot(contains(gone)), reason: '$locale still has $gone');
      }
    }
  });
}
