// Every renderer family should be rendered by at least one fixture.
//
// A family can be mapped, have a builder, and never once be rendered by a
// test - which is how eight tools rendered as raw JSON while the suite was
// green. The fixture list is the package's rendering evidence, so a family
// with no fixture has none.
//
// Twenty-six of the thirty-five families have no fixture today. That list is
// a starting debt, not a permission: it only shrinks. Adding a family, or
// adding a fixture, has to move it, and the second test fails if a listed
// family becomes covered without the entry being deleted.
import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';

/// Families with no fixture yet. Delete entries as fixtures land; never add.
const _knownUncovered = <ToolFamily>{
  ToolFamily.message,
  ToolFamily.taskControl,
  ToolFamily.skill,
  ToolFamily.workflow,
  ToolFamily.nodeRepl,
  ToolFamily.planGuidance,
  ToolFamily.switchMode,
  ToolFamily.cua,
  ToolFamily.submitResult,
  ToolFamily.workflowQuestion,
  ToolFamily.escalate,
  ToolFamily.automation,
  ToolFamily.ask,
  ToolFamily.workflowRuns,
  ToolFamily.offPeak,
  ToolFamily.codeSearch,
  ToolFamily.repoMap,
  ToolFamily.sessionSearch,
  ToolFamily.sessionContext,
  ToolFamily.recall,
  ToolFamily.doctor,
  ToolFamily.harness,
  ToolFamily.providers,
  ToolFamily.db,
  ToolFamily.goal,
  ToolFamily.memoryWrite,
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
            !_knownUncovered.contains(f))
          f
    ];
    expect(newly, isEmpty,
        reason: 'these families have no fixture and are not on the known list, '
            'so nothing renders them: $newly');
  });

  test('the known list only shrinks', () {
    final fixed = [
      for (final f in _knownUncovered)
        if (covered.contains(f)) f
    ];
    expect(fixed, isEmpty,
        reason: 'these families now have a fixture, so delete them from the '
            'list: $fixed');
  });
}
