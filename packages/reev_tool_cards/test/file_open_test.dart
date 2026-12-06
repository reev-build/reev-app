// A tool row that names a file is the entry point into the workspace pane: the
// reference's side pane takes a file from the row it acted on, and our cards
// already draw that file as a chip (Read) or in the summary (Edit). What was
// missing is the path leaving the card and a handler to open it.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';
import 'test_fonts.dart';

void _noop(String _) {}

ToolCallRow _row(String name, Map<String, Object?> input) =>
    ToolCallRow.fromJson({
      'toolCallId': 't1',
      'toolName': name,
      'status': 'completed',
      'input': input,
    });

Widget _host(Widget child) => MaterialApp(
      theme: ReevTheme.zaiLight(),
      home: Scaffold(body: SizedBox(width: 360, child: child)),
    );

void main() {
  setUpAll(loadTestFonts);
  final reg = ToolRendererRegistry();
  const ctx = ToolContext(workspacePath: '/ws');

  test('Read carries the file it read', () {
    final s = reg.build(_row('Read', {'file_path': '/ws/lib/a.dart'}), ctx);
    expect(s.filePath, '/ws/lib/a.dart');
  });

  test('Edit carries the file it changed', () {
    final s = reg.build(_row('Edit', {'file_path': '/ws/lib/b.dart'}), ctx);
    expect(s.filePath, '/ws/lib/b.dart');
  });

  test('Write carries its file through the same builder', () {
    final s = reg.build(
        _row('Write', {'file_path': '/ws/lib/c.dart', 'content': 'x'}), ctx);
    expect(s.filePath, '/ws/lib/c.dart');
  });

  test('a tool that names no file carries none', () {
    final s = reg.build(_row('Bash', {'command': 'ls'}), ctx);
    expect(s.filePath, isNull);
  });

  test('a read-only host offers no file jump', () {
    const ro =
        ToolContext(workspacePath: '/ws', readOnly: true, openFile: _noop);
    expect(ro.openFileIfAllowed, isNull);
  });

  test('a live host offers the jump it was given', () {
    const live = ToolContext(workspacePath: '/ws', openFile: _noop);
    expect(live.openFileIfAllowed, isNotNull);
  });

  testWidgets('tapping the file chip opens that file', (t) async {
    final s = reg.build(_row('Read', {'file_path': '/ws/lib/a.dart'}), ctx);
    String? opened;
    await t.pumpWidget(_host(ToolCard(
      id: 't1',
      spec: s,
      l10n: const ToolStrings('en'),
      onOpenFile: (p) => opened = p,
    )));
    await t.tap(find.text('a.dart'));
    expect(opened, '/ws/lib/a.dart');
  });

  testWidgets('with no handler the chip stays plain text', (t) async {
    final s = reg.build(_row('Read', {'file_path': '/ws/lib/a.dart'}), ctx);
    await t.pumpWidget(_host(
        ToolCard(id: 't1', spec: s, l10n: const ToolStrings('en'))));
    await t.tap(find.text('a.dart'));
    expect(t.takeException(), isNull);
  });
}
