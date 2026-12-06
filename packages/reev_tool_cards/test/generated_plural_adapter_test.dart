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
}
