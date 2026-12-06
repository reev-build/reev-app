// Every tool the engine's contract declares has a family, or a recorded reason
// it does not.
//
// The other two gates cannot see this. fixture_coverage only sees names that
// have a fixture, and identity.dart only sees names that are in the map, so a
// contract name with neither renders as the unknown card and nothing fails -
// which is how OffPeakList survived a green suite with its fixture sitting in
// rows.json, and how LS still would. This reads the contract itself: the one
// list of tool names the engine is supposed to answer to.
import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';

const _contract =
    '../../backend/crates/reev-agent-tools/src/contract/tools.json';

/// Contract names that deliberately have no family, with the reason. A mapping
/// for a name that cannot appear is worse than the gap, because it looks like
/// coverage and nobody looks twice.
const _deliberatelyUnmapped = <String>{
  // ReplyToChannel: the reference's Feishu/Lark tool. No device equivalent and
  // no implementation anywhere in the tree; reev-android/src/toolset_coverage.rs
  // records it as KNOWN_UNKNOWN and its schema was removed in d302.
  'ReplyToChannel',
};

List<String> contractNames() {
  final f = File(_contract);
  if (!f.existsSync()) {
    throw StateError('the engine contract is not at ${f.absolute.path}: '
        'this gate compares the map against it, so it runs inside the repo');
  }
  final d = jsonDecode(f.readAsStringSync()) as List;
  return [for (final t in d) (t as Map)['name'] as String];
}

void main() {
  final names = contractNames();

  test('the contract parses', () {
    expect(names.length, greaterThan(40),
        reason: 'the engine contract is the source for this gate');
  });

  test('every contract tool has a family or a recorded reason', () {
    final missing = [
      for (final n in names)
        if (familyOf(n) == ToolFamily.unknown &&
            !_deliberatelyUnmapped.contains(n))
          n
    ];
    expect(missing, isEmpty,
        reason: 'these contract tools have no entry in _names, so a row for '
            'any of them renders as the unknown card: $missing');
  });

  test('the deliberately-unmapped list only shrinks', () {
    final fixed = [
      for (final n in _deliberatelyUnmapped)
        if (familyOf(n) != ToolFamily.unknown) n
    ];
    expect(fixed, isEmpty,
        reason: 'these now have a family, so delete them from the list: $fixed');
  });
}
