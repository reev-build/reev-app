import 'package:flutter_test/flutter_test.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';

const _ws = '/data/user/0/ai.reev/files/workspace';

ToolContext _ctx() =>
    ToolContext(l10n: ToolStrings('en'), workspacePath: _ws);

ToolCallRow _row(String tool, Map<String, Object?> input) => ToolCallRow(
      toolCallId: 'c1',
      toolName: tool,
      status: ToolRowStatus.success,
      input: input,
    );

void main() {
  test('Read and Edit spell the same file the same way', () {
    final read = buildRead(_row('Read', {'file_path': '$_ws/lib/parser.dart'}), _ctx());
    final edit = buildEdit(_row('Edit', {'file_path': '$_ws/lib/parser.dart'}), _ctx());
    // The file name is the chip, the directory follows it with the reference's
    // trailing slash - in both cards, because it is the same file.
    expect(read.primaryText, 'parser.dart');
    expect(edit.primaryText, 'parser.dart');
    expect(read.secondaryText, 'lib/');
    expect(edit.secondaryText, 'lib/');
  });

  test('the directory is relative to the workspace, never the absolute path',
      () {
    final read = buildRead(
        _row('Read', {'file_path': '$_ws/apps/web/src/main.ts'}), _ctx());
    expect(read.secondaryText, 'apps/web/src/');
    expect(read.secondaryText, isNot(contains('/data/user')));
  });

  test('a file at the workspace root has no directory at all', () {
    final read = buildRead(_row('Read', {'file_path': '$_ws/README.md'}), _ctx());
    final edit = buildEdit(_row('Edit', {'file_path': '$_ws/README.md'}), _ctx());
    expect(read.secondaryText, isNull);
    expect(edit.secondaryText, isNull);
  });
}
