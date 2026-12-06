// Every tool the reference contract names must have a renderer family.
//
// The map is otherwise only checked by eye, and twice tonight a tool existed
// with no family and rendered as raw JSON. This reads the contract itself -
// backend/crates/reev-agent-tools/src/contract/tools.json - so a tool added to
// the contract without a family turns this red instead of turning up in a
// screenshot. The last two cases are the controls: they prove the check can
// fail, so a green run means something.
import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';

const _contractPath =
    '../../backend/crates/reev-agent-tools/src/contract/tools.json';

List<String> contractToolNames() {
  final f = File(_contractPath);
  if (!f.existsSync()) return const [];
  final d = jsonDecode(f.readAsStringSync());
  final list = d is List ? d : (d as Map)['tools'] as List;
  return [for (final t in list) (t as Map)['name'] as String];
}

void main() {
  final names = contractToolNames();

  test('the contract is readable from this package', () {
    // A moved contract must fail loudly rather than silently skip the check.
    expect(names, isNotEmpty,
        reason: 'contract not found at $_contractPath - update the path, '
            'do not delete this test');
    expect(names.length, greaterThan(40));
  });

  test('every contract tool has a renderer family', () {
    final unmapped = [
      for (final n in names)
        if (familyOf(n) == ToolFamily.unknown) n
    ];
    expect(unmapped, isEmpty,
        reason: 'these tools are in the contract and map to no family, so they '
            'render as raw JSON: $unmapped');
  });

  test('every family has a builder of its own', () {
    final fallbacks = [
      for (final f in ToolFamily.values)
        if (f != ToolFamily.unknown && builderFor(f) == buildFallback) f
    ];
    expect(fallbacks, isEmpty,
        reason: 'these families fall through to the raw fallback: $fallbacks');
  });

  test('every family is reachable from the map', () {
    final reached = {
      for (final n in [...names, ...mappedToolNames]) familyOf(n)
    };
    final orphans = [
      for (final f in ToolFamily.values)
        if (f != ToolFamily.unknown && !reached.contains(f)) f
    ];
    expect(orphans, isEmpty,
        reason: 'these families are defined and no contract tool reaches them: '
            '$orphans');
  });

  test('the check can fail', () {
    expect(familyOf('TotallyUnknownTool'), ToolFamily.unknown);
    expect(familyOf('GetWorkflowRun'), isNot(ToolFamily.unknown));
    expect(familyOf('ToolSearch'), isNot(ToolFamily.unknown));
    expect(familyOf('ListModels'), isNot(ToolFamily.unknown));
    expect(familyOf('ResumeWorkflowRun'), isNot(ToolFamily.unknown));
  });
}
