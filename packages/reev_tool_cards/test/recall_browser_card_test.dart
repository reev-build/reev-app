import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';

ToolCallRow row(String tool, Map<String, Object?> input, {String? output}) =>
    ToolCallRow.fromJson({
      'toolCallId': 't1',
      'toolName': tool,
      'status': 'success',
      'input': input,
      if (output != null) 'output': {'text': output},
    });

void main() {
  final reg = ToolRendererRegistry();
  const ctx = ToolContext(workspacePath: '/ws');
  ToolCardSpec build(ToolCallRow r) => reg.build(r, ctx);

  group('Recall', () {
    test('the headline is the record\'s first readable line', () {
      final s = build(row('Recall', {'id': 'a1b2c3d4e5f6'},
          output: '# Deploy notes\n\nrun the migrator first'));
      expect(s.primaryText, '# Deploy notes');
      expect(s.secondaryText, 'a1b2c3d4e5f6');
      expect(s.secondaryMono, isTrue);
    });

    test('a record that opens with JSON does not get "{" as its headline', () {
      // The first line is "{" and the second is a key: the key is the first
      // thing that could be read as words, so it wins.
      final s = build(row('Recall', {'id': 'a1b2c3d4e5f6'},
          output: '{\n  "name": "deploy",\n  "steps": 3\n}'));
      expect(s.primaryText, '"name": "deploy",');
    });

    test('a record with no readable line has no headline', () {
      final s =
          build(row('Recall', {'id': 'a1b2c3d4e5f6'}, output: '1234\n5678'));
      expect(s.primaryText, '');
      expect(s.secondaryText, 'a1b2c3d4e5f6');
    });

    test('a slice carries its offset next to the id', () {
      final s = build(row('Recall', {'id': 'a1b2c3d4e5f6', 'offset': 40000},
          output: 'x\nmore'));
      expect(s.secondaryText, 'a1b2c3d4e5f6 \u00b7 offset 40000');
    });

    test('an empty record still names the tombstone it restored', () {
      final s = build(row('Recall', {'id': 'a1b2c3d4e5f6'}));
      expect(s.primaryText, '');
      expect(s.secondaryText, 'a1b2c3d4e5f6');
    });

    test('the id is never the headline', () {
      final s = build(
          row('Recall', {'id': 'a1b2c3d4e5f6'}, output: 'file listing\n- a'));
      expect(s.primaryText, isNot(contains('a1b2c3d4e5f6')));
    });
  });

  group('Browser', () {
    test('a command with a url shows the url and nothing else', () {
      final s = build(row('Browser', {
        'command': {'method': 'navigate', 'url': 'https://example.com/pricing'}
      }));
      expect(s.primaryText, 'https://example.com/pricing');
      expect(s.secondaryText, isNull);
      expect(s.primaryText, isNot(contains('navigate')));
    });

    test('a command with no url shows no method name', () {
      // 36 command names reach this row; printing one is a wire identifier in
      // the reader's face, and a catalog of 36 is a table nobody reads. The
      // command's own output is the body.
      final s = build(row('Browser', {
        'command': {'method': 'getConsoleLogs'}
      }));
      expect(s.primaryText, '');
      expect(s.secondaryText, isNull);
    });
  });
}
