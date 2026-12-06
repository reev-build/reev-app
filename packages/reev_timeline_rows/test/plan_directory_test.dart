// The Plans section's model: the title rule, the markdown precedence, and the
// rows the panel lists. Cases mirror the reference's own test file
// (planToolCall.test.ts) so the two cannot drift.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_timeline_rows/reev_timeline_rows.dart';

void main() {
  group('planDirectoryTitle', () {
    test('takes the first H1, not an earlier H2', () {
      expect(planDirectoryTitle('\n## 摘要\n\n# 最终实施计划\n'), '最终实施计划');
    });

    test('falls back to the first text line with its decoration stripped', () {
      expect(planDirectoryTitle('\n> 只有一行摘要\n\n- 细节'), '只有一行摘要');
    });

    test('whitespace only yields no title', () {
      expect(planDirectoryTitle(' \n\t'), isNull);
    });

    test('a closing hash run is not part of the title', () {
      expect(planDirectoryTitle('# Release plan ###\n\nbody'), 'Release plan');
    });
  });

  group('extractPlanContent', () {
    test('prefers the parsed input and keeps the plan file path', () {
      final c = extractPlanContent({
        'input': {'plan': '# 计划\n\n- 第一步', 'planFilePath': '.zcode/plans/demo.md'},
        'output': 'fallback',
      });
      expect(c?.markdown, '# 计划\n\n- 第一步');
      expect(c?.planFilePath, '.zcode/plans/demo.md');
    });

    test('reads a completed plan out of serialized input text', () {
      final c = extractPlanContent({
        'inputText': '{"plan":"# 冷恢复计划"}',
        'output': {'content': 'tool finished'},
      });
      expect(c?.markdown, '# 冷恢复计划');
    });

    test('incomplete streaming input text falls through instead of throwing', () {
      final c = extractPlanContent({
        'inputText': '{"plan":"# half',
        'output': 'the finished plan',
      });
      expect(c?.markdown, 'the finished plan');
    });

    test('a bare string source is the markdown itself', () {
      expect(extractPlanContent({'output': '  # bare  '})?.markdown, '# bare');
    });

    test('no plan anywhere yields nothing', () {
      expect(extractPlanContent({'output': {'status': 'ok'}}), isNull);
    });
  });

  group('sessionPlanItems', () {
    Map<String, dynamic> row(int id, String status, String plan,
            {String name = 'ExitPlanMode', String? call}) =>
        {
          'rowId': id,
          'kind': 'toolCall',
          'toolName': name,
          'toolCallId': call ?? 'tc$id',
          'status': status,
          'input': {'plan': plan},
        };

    test('settled plan calls become rows, newest first', () {
      final items = sessionPlanItems([
        row(3, 'success', '# First'),
        row(9, 'error', '# Second'),
        row(11, 'cancelled', 'no heading here'),
      ]);
      expect(items.map((i) => i.toolCallId), ['tc11', 'tc9', 'tc3']);
      // No heading: the first line is the title, per the reference's rule.
      expect(items.map((i) => i.title), ['no heading here', 'Second', 'First']);
    });

    test('running, streaming and non-plan rows are not listed', () {
      final items = sessionPlanItems([
        row(1, 'running', '# Not yet'),
        row(2, 'inputStreaming', '# Still typing'),
        row(3, 'success', '# A plan', name: 'Read'),
        row(4, 'success', '# Kept'),
      ]);
      expect(items.map((i) => i.toolCallId), ['tc4']);
    });

    test('a bare string output is the plan itself, as in the reference', () {
      final items = sessionPlanItems([
        {
          'rowId': 5,
          'kind': 'toolCall',
          'toolName': 'ExitPlanMode',
          'toolCallId': 'tc5',
          'status': 'success',
          'output': 'approved',
        },
      ]);
      // extractPlanMarkdown treats a bare string source as the markdown, so a
      // call whose output is a sentence lists with that sentence as its title.
      expect(items.single.title, 'approved');
    });

    test('the tool name is matched case-insensitively', () {
      final items = sessionPlanItems([row(7, 'success', '# Lower', name: 'exitplanmode')]);
      expect(items.single.toolCallId, 'tc7');
    });
  });
}
