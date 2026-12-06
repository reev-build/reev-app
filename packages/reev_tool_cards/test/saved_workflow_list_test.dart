// ListSavedWorkflows answers with the saved list itself
// (list-saved-workflows-presentation.tsx: ListSavedWorkflowsPresentation): one
// row per workflow, then the files that would not read. The display carries the
// list, so every case here goes through a real saved_workflow_list payload.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';

void main() {
  final reg = ToolRendererRegistry();
  final ctx = ToolContext(workspacePath: '/ws', l10n: ToolStrings('en'));

  Map<String, Object?> wf(
    String name, {
    String? description,
    String scope = 'project',
    List<String> argNames = const [],
    String path = '/ws/.reev/workflows/x.md',
  }) =>
      {
        'name': name,
        'scope': scope,
        'path': path,
        'argNames': argNames,
        if (description != null) 'description': description,
      };

  ToolCallRow row(String status,
          {Map<String, Object?>? display, String output = ''}) =>
      ToolCallRow.fromJson({
        'toolCallId': 'l1',
        'toolName': 'ListSavedWorkflows',
        'status': status,
        'input': const <String, Object?>{},
        'output': {
          'text': output,
          if (display != null) 'display': display,
        },
      });

  Map<String, Object?> list(List<Map<String, Object?>> workflows,
          {List<Map<String, Object?>> invalid = const []}) =>
      {
        'kind': 'saved_workflow_list',
        'workflows': workflows,
        'invalid': invalid,
      };

  List<List<String>> sections(ToolCardSpec s) => s.bodyData.cast<List<String>>();

  test('a saved workflow is one row: its name, then its scope, what it does and its arguments',
      () {
    final s = reg.build(
        row('success',
            display: list([
              wf('deploy',
                  description: 'Ships the service.',
                  argNames: ['env', 'tag']),
            ])),
        ctx);
    final secs = sections(s);
    expect(secs.length, 1, reason: 'one workflow is one row');
    expect(secs.single[0], 'deploy', reason: 'the name heads the row');
    expect(secs.single[1].split('\n'), [
      'project',
      'Ships the service.',
      'env \u00b7 tag',
    ], reason: 'scope, then the description, then the arguments it takes');
  });

  test('a global workflow says where it is visible', () {
    final s = reg.build(
        row('success', display: list([wf('review', scope: 'global')])), ctx);
    expect(sections(s).single[1].split('\n').first,
        'Global \u00b7 visible from every project',
        reason: 'the catalog\'s own sentence, since there is no short badge word');
  });

  test('the count is the summary line, singular for one', () {
    final two = reg.build(
        row('success', display: list([wf('a'), wf('b')])), ctx);
    expect(two.primaryText, '2 workflows');
    final one = reg.build(row('success', display: list([wf('a')])), ctx);
    expect(one.primaryText, '1 workflow');
  });

  test('an empty list is the catalog sentence, and opens nothing', () {
    final s = reg.build(row('success', display: list(const [])), ctx);
    expect(s.primaryText, 'No saved workflows in this project');
    expect(sections(s), isEmpty);
    expect(s.canToggle, isFalse);
  });

  test('a file that would not read is visible with its reason, not dropped', () {
    final s = reg.build(
        row('success',
            display: list([wf('deploy')], invalid: [
              {'path': '/ws/.reev/workflows/broken.md', 'reason': 'bad yaml'}
            ])),
        ctx);
    final secs = sections(s);
    expect(secs.last[1], '/ws/.reev/workflows/broken.md: bad yaml',
        reason: 'the path and why it failed, on one line');
    expect(secs.last[2], 'error');
    expect(
        secs.any((e) => e[1].contains('could not be read')), isFalse,
        reason: 'the invalid-list header stays absent by the owner\'s call');
  });

  test('a row with no display keeps the tool\'s own text', () {
    final s = reg.build(
        row('success', output: '- deploy (project): Ships the service.'),
        ctx);
    expect(s.bodyData.cast<List<String>>().single[1],
        '- deploy (project): Ships the service.');
    expect(s.primaryText, '', reason: 'no display, no count to claim');
  });

  test('the kind word follows the call', () {
    expect(reg.build(row('running', display: list(const [])), ctx).kindLabel,
        'Listing saved workflows');
    expect(reg.build(row('success', display: list(const [])), ctx).kindLabel,
        'Saved workflows');
  });
}
