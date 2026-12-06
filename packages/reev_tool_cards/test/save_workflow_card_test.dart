// SaveWorkflow's card is the record of a decision already made: the name on the
// summary line, the overwrite mark beside it, and behind the toggle where it
// landed and what it says (save-workflow.tsx: SaveWorkflowToolCallBlock). The
// gate has no display payload, so everything here comes from the input.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';

void main() {
  final reg = ToolRendererRegistry();
  final ctx = ToolContext(workspacePath: '/ws', l10n: ToolStrings('en'));

  ToolCallRow row(String status, Map<String, Object?> input) =>
      ToolCallRow.fromJson({
        'toolCallId': 's1',
        'toolName': 'SaveWorkflow',
        'status': status,
        'input': input,
        'output': {'text': 'saved'},
      });

  List<List<String>> sections(ToolCardSpec s) => s.bodyData.cast<List<String>>();

  List<String> bodies(ToolCardSpec s) => sections(s).map((e) => e[1]).toList();

  test('the name is the summary line, and the overwrite mark sits beside it', () {
    final s = reg.build(
        row('success', {'name': 'deploy', 'overwrite': true, 'path': '/w/deploy.md'}),
        ctx);
    expect(s.primaryText, 'deploy');
    expect(s.kindDetail, 'overwrite',
        reason: 'a replaced file is a fact the reader needs on the closed row');
  });

  test('an absent overwrite field claims nothing', () {
    final s = reg.build(row('success', {'name': 'deploy'}), ctx);
    expect(s.kindDetail, isNull,
        reason: 'a missing field cannot assert that a file is already there');
  });

  test('an unnamed row falls back to the catalog word, not to silence', () {
    final s = reg.build(row('success', {'path': '/w/x.md'}), ctx);
    expect(s.primaryText, 'Workflow script');
  });

  test('the body is the description, the scope, the path and when to use', () {
    final s = reg.build(
        row('success', {
          'name': 'deploy',
          'description': 'Deploys the service.',
          'whenToUse': 'When the service must ship.',
          'path': '/w/deploy.md',
          'scope': 'project',
        }),
        ctx);
    final secs = sections(s);
    expect(secs[0][1], 'Deploys the service.',
        reason: 'the description leads the body');
    expect(secs[1], ['Scope', 'Project', 'subtle'],
        reason: 'the scope row sits above the path');
    expect(secs[2], ['Path', '/w/deploy.md', 'code'],
        reason: 'the landing path is drawn as a path');
    expect(secs[3], ['When to use', 'When the service must ship.', 'prose']);
  });

  test('a global save says where it is visible', () {
    final s = reg.build(row('success', {'name': 'x', 'scope': 'global'}), ctx);
    expect(bodies(s), contains('Global \u00b7 visible from every project'),
        reason: 'the catalog\'s own sentence, not an invented badge word');
  });

  test('a shadowing save says which side it hides', () {
    final hides = reg.build(
        row('success', {'name': 'x', 'shadowing': 'hides_global'}), ctx);
    expect(bodies(hides),
        contains('A global workflow with this name will be hidden by this one'));
    final hidden = reg.build(
        row('success', {'name': 'x', 'shadowing': 'hidden_by_project'}), ctx);
    expect(bodies(hidden),
        contains('This project already has a workflow with this name, which will hide this one here'));
  });

  test('the kind word follows the call: saving while it runs, saved after', () {
    expect(reg.build(row('running', {'name': 'x'}), ctx).kindLabel,
        'Saving workflow');
    expect(reg.build(row('success', {'name': 'x'}), ctx).kindLabel,
        'Saved workflow');
  });

  test('an empty input opens nothing', () {
    final s = reg.build(row('success', const {}), ctx);
    expect(sections(s), isEmpty);
    expect(s.canToggle, isFalse);
  });
}
