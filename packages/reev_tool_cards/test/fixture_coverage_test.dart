// Every renderer family should be rendered by at least one fixture.
//
// A family can be mapped, have a builder, and never once be rendered by a
// test - which is how eight tools rendered as raw JSON while the suite was
// green. The fixture list is the package's rendering evidence, so a family
// with no fixture has none.
//
// Seven of the thirty-six families have no fixture today, and they are not
// one kind of debt. Three are reachable and owe a fixture; four have no tool
// in the runtime registry at all, so no row can ever arrive and a fixture
// would be a rendering test for a shape nothing produces. Both lists only
// shrink, and the tests fail if a listed family becomes covered without the
// entry being deleted.
import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';

/// Reachable families with no fixture yet: the tool exists and the host
/// registers it, so a row can arrive and nothing renders it.
const _knownUncovered = <ToolFamily>{
  ToolFamily.submitResult,
  ToolFamily.workflowQuestion,
  ToolFamily.escalate,
};

/// Families with no registered tool and no fixture. A fixture here would
/// render a shape no call can produce, so they are out of the count rather
/// than owed. Each one names the evidence that it cannot be called today;
/// when a host starts registering the tool, move the family up to
/// `_knownUncovered`.
///
/// Two more families are in the same position and already have fixtures from
/// batch one: `offPeak` (OffPeakCreate/List, registered only by
/// AgentTools::with_offpeak) and `sessionContext` (ReadSessionContext,
/// registered only by AgentTools::with_session_context). Neither host calls
/// those builders, so those two fixtures are faithful to the impl and render
/// a row the app will not produce until the host registers the tools. They
/// stay out of both lists because they are covered.
///
/// Covered is only true while every tool name in the fixture file also has an
/// identity entry. `offpeak` is a List row, and while `offpeaklist` was missing
/// from identity.dart it lowercased to a name the map did not know, fell to
/// ToolFamily.unknown, and the family read as uncovered with its fixture
/// sitting right there in the file. The gate was telling the truth; the map
/// was the stale side, and a row whose tool name is not in the map is not
/// coverage of anything, however well it renders.
const _noRegisteredTool = <ToolFamily>{
  // AskUserQuestion: contract/tools.json only. No Tool impl anywhere in
  // reev-agent-tools; the question flow lives in the bot service instead.
  ToolFamily.ask,
  // `workflowRuns` used to sit here, on the claim that ListWorkflowRuns and
  // GetWorkflowRun had no implementation and nothing registered them. Both
  // halves were wrong: `workflow_runs.rs` implements the pair and
  // `reev-android/src/workflow_host.rs` registers it, so a row can arrive and
  // the family now has fixtures. `ResumeWorkflowRun` is the one still uncalled
  // (`with_resume_workflow_run` runs only from `workflow_resume.rs`'s tests),
  // and it shares this family, so it is covered by them rather than listed.
  // MemoryWrite: no impl; the name appears only as a tool-call fixture in the
  // memory-extract test.
  ToolFamily.memoryWrite,
  // GoalRead: implemented in reev-agent-core (goal_read.rs) as a ToolRuntime
  // wrapper, and no host installs GoalReadTools.
  ToolFamily.goal,
  // switchMode: ExitPlanMode was its only wire name and now belongs to
  // planGuidance (identity.dart), because the app draws the real plan card for
  // that family and the plan he approves is what the card must be. No host
  // tool maps to switchMode any more, so nothing can draw it.
  ToolFamily.switchMode,
  // cua: the reference's computer-use tools arrive as mcp__*computer_use or
  // cua_* names, and this build's Android host registers none of them. (The
  // in-app Browser tool is a different tool and now has its own family.)
  ToolFamily.cua,
};

Set<ToolFamily> coveredFamilies() {
  final f = File('test/fixtures/rows.json');
  final d = jsonDecode(f.readAsStringSync()) as Map<String, dynamic>;
  return {
    for (final v in d.values)
      familyOf(((v as Map)['toolName'] as String?) ?? '')
  };
}

void main() {
  final covered = coveredFamilies();

  test('the fixture file is readable and covers something', () {
    expect(covered.length, greaterThan(4));
  });

  test('no family is uncovered without being on the list', () {
    final newly = [
      for (final f in ToolFamily.values)
        if (f != ToolFamily.unknown &&
            !covered.contains(f) &&
            !_knownUncovered.contains(f) &&
            !_noRegisteredTool.contains(f))
          f
    ];
    expect(newly, isEmpty,
        reason: 'these families have no fixture and are not on the known list, '
            'so nothing renders them: $newly');
  });

  test('the known list only shrinks', () {
    final fixed = [
      for (final f in [..._knownUncovered, ..._noRegisteredTool])
        if (covered.contains(f)) f
    ];
    expect(fixed, isEmpty,
        reason: 'these families now have a fixture, so delete them from '
            'whichever list they are on: $fixed');
  });
}
