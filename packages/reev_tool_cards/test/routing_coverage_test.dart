// Routing coverage: every tool name from the port-plan inventory (plus the
// fallback path) must produce a card, in en and ar.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';

void main() {
  test('registry end-to-end through the package export', () {
    final reg = ToolRendererRegistry();
    for (final locale in ['en', 'ar']) {
    final ctx = ToolContext(workspacePath: '/ws', l10n: ToolStrings(locale));
    for (final name in [
      'Read', 'Write', 'Edit', 'Bash', 'Glob', 'Grep', 'LS', 'WebSearch', 'WebFetch',
      'TodoWrite', 'TodoRead', 'SendMessage', 'RespondToCoordinator',
      'TaskOutput', 'TaskStop', 'Agent', 'Task', 'Skill',
      'CreateWorkflow', 'FillWorkflowHole',
      'EvalWorkflowSnippet', 'ResolveWorkflowQuestion',
      'js', 'EnterPlanMode', 'ExitPlanMode', 'CronCreate',
      'escalate', 'submit_result', 'ApplyPatch', 'MultiEdit',
      'mcp__fs__read', 'mcp__computer_use__left_click',
      'mcp__plugin_zcode_cua_computer_use__type',
      // Our own tools, plus the shared ones the family map used to miss.
      'AskUserQuestion', 'ListWorkflowRuns', 'GetWorkflowRun', 'ListSavedWorkflows', 'ListModels', 'OffPeakCreate',
      'CodeSearch', 'RepoMap', 'SessionSearch', 'ReadSessionContext', 'Recall',
      'Doctor', 'ManageHarness', 'ManageProviders', 'DbQuery', 'DbSchema',
      'DbSearch', 'DbProfile', 'DbRules', 'DbLookup', 'DbRelation', 'DbStatus',
      'GoalRead', 'MemoryWrite', 'AmendWorkflow', 'SaveWorkflow', 'js_reset',
      'js_add_node_module_dir', 'TotallyUnknownTool',
    ]) {
      final row = ToolCallRow.fromJson({
        'toolCallId': 'c-$name',
        'toolName': name,
        'status': 'success',
        'input': <String, Object?>{},
        'output': {'text': ''},
      });
      final spec = reg.build(row, ctx);
      // node-repl intentionally has no kind label (summary-only, like the original)
      expect(spec.kindLabel.isNotEmpty || spec.primaryText.isNotEmpty, true,
          reason: name);
    }
    // grouping API
    final groups = groupRows(const []);
    expect(groups, isEmpty);
  }
  });
}
