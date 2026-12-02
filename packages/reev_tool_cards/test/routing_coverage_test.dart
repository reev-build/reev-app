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
      'Read', 'Write', 'Edit', 'Bash', 'Glob', 'Grep', 'WebSearch', 'WebFetch',
      'TodoWrite', 'TodoRead', 'GoalRead', 'SendMessage', 'RespondToCoordinator',
      'TaskOutput', 'TaskStop', 'Agent', 'Task', 'spawn_agent', 'Skill',
      'CreateWorkflow', 'AmendWorkflow', 'FillWorkflowHole', 'SaveWorkflow',
      'ListSavedWorkflows', 'GetWorkflowRun', 'ListWorkflowRuns',
      'EvalWorkflowSnippet', 'ResumeWorkflowRun', 'ResolveWorkflowQuestion',
      'ListModels', 'js', 'js_reset', 'AskUserQuestion', 'ReadSessionContext',
      'EnterPlanMode', 'ExitPlanMode', 'ToolSearch', 'CronCreate',
      'OffPeakCreate', 'escalate', 'submit_result', 'ApplyPatch', 'MultiEdit',
      'mcp__fs__read', 'mcp__computer_use__left_click',
      'mcp__plugin_zcode_cua_computer_use__type', 'TotallyUnknownTool',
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
