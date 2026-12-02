import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/plan_pane.dart';

void main() {
  group('extractPlanMarkdown (port of planToolCall.ts)', () {
    test('bare string passes through trimmed', () {
      expect(extractPlanMarkdown('  # Plan\n- step  '), '# Plan\n- step');
    });
    test('reads plan / text / content keys in order', () {
      expect(extractPlanMarkdown({'plan': 'P', 'text': 'T'}), 'P');
      expect(extractPlanMarkdown({'text': 'T', 'content': 'C'}), 'T');
      expect(extractPlanMarkdown({'content': 'C'}), 'C');
    });
    test('blank and missing values yield null', () {
      expect(extractPlanMarkdown('   '), isNull);
      expect(extractPlanMarkdown({'plan': '  '}), isNull);
      expect(extractPlanMarkdown(42), isNull);
      expect(extractPlanMarkdown(null), isNull);
    });
  });

  group('planMarkdownForRow', () {
    test('input wins over output', () {
      expect(
        planMarkdownForRow({'input': {'plan': 'IN'}, 'output': 'OUT'}),
        'IN',
      );
    });
    test('inputText JSON is decoded when input is absent', () {
      expect(
        planMarkdownForRow({'inputText': '{"plan":"JSON"}'}),
        'JSON',
      );
    });
    test('partial JSON while streaming falls back to output', () {
      expect(
        planMarkdownForRow({'inputText': '{"plan":"cut', 'output': 'OUT'}),
        'OUT',
      );
    });
    test('nothing usable yields null', () {
      expect(planMarkdownForRow(const {}), isNull);
    });
  });
}
