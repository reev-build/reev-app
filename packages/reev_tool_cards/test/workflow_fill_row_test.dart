// The fill row's streaming state has no name.
//
// The reference's first title state is a shimmer with no number and no name
// (docs/dynamic-workflow/presentation.md, "The fill row"). The name exists only
// in the display's `fill` block, which the tool writes from the resolved hole
// when the call comes back. The row's own input carries run_id, hole_id and
// script and nothing else, so reading the name from there drew the site id:
// "Filling hole · h1", the titling the spec records from the first live chain
// test. An absent name is the correct state, so the fallback is gone.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';

void main() {
  final reg = ToolRendererRegistry();
  final ctx = ToolContext(workspacePath: '/ws', l10n: ToolStrings('en'));

  ToolCallRow row(String status, {Map<String, Object?>? output}) =>
      ToolCallRow.fromJson({
        'toolCallId': 'f1',
        'toolName': 'FillWorkflowHole',
        'status': status,
        'input': {'run_id': 'r1', 'hole_id': 'h1', 'script': 'await agent("x");'},
        if (output != null) 'output': output,
      });

  test('while the body streams the row shows no name, not the site id', () {
    final spec = reg.build(row('running'), ctx);
    expect(spec.primaryText, isNot(contains('h1')));
    expect(spec.primaryText.trim(), isEmpty);
  });

  test('a joined fill row shows the name from the display fill block', () {
    final spec = reg.build(
        row('success', output: {
          'text': 'ok',
          'display': {
            'kind': 'create_workflow',
            'ok': true,
            'fill': {'siteId': 'h1', 'name': 'collect data'},
          },
        }),
        ctx);
    expect(spec.primaryText, '· collect data');
  });
}
