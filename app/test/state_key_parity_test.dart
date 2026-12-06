import 'dart:io';

import 'package:flutter_test/flutter_test.dart';

/// The protocol declares which conversation state keys are legal
/// (`backend/crates/reev-protocol/src/frame.rs`, `STATE_PATCH_KEYS`); the client
/// accepts a set of them in `packages/reev_state/lib/src/ws/wire_assembler.dart`
/// (`_stateKeys`). A key the client accepts and the protocol never sends is a
/// surface that renders nothing forever - `subagents` and `plan` were both that
/// - and a key the protocol sends and the client drops is data lost silently.
///
/// Both sides are read from source on purpose. A third hand-kept list in this
/// file would agree with itself while the two real ones drifted, which is the
/// mistake this test exists to catch.
void main() {
  test('the client accepts exactly the state keys the protocol declares', () {
    final rustSrc = _read([
      '../backend/crates/reev-protocol/src/frame.rs',
      'backend/crates/reev-protocol/src/frame.rs',
    ]);
    final dartSrc = _read([
      '../packages/reev_state/lib/src/ws/wire_assembler.dart',
      'packages/reev_state/lib/src/ws/wire_assembler.dart',
    ]);

    final protocol = _keys(rustSrc, 'pub const STATE_PATCH_KEYS', '];',
        RegExp(r'"([^"]+)"'));
    final client =
        _keys(dartSrc, 'const _stateKeys', '};', RegExp(r"'([^']+)'"));

    // An empty parse on either side would make the comparison below pass while
    // testing nothing, so it fails first and says which file went unreadable.
    expect(protocol, isNotEmpty,
        reason: 'no keys parsed from frame.rs: STATE_PATCH_KEYS moved, was '
            'renamed, or its literal list no longer ends with "];"');
    expect(client, isNotEmpty,
        reason: 'no keys parsed from wire_assembler.dart: _stateKeys moved, '
            'was renamed, or its literal set no longer ends with "};"');

    final clientOnly = client.difference(protocol).toList()..sort();
    final protocolOnly = protocol.difference(client).toList()..sort();
    if (clientOnly.isEmpty && protocolOnly.isEmpty) return;

    fail('The client and the protocol disagree about which conversation state '
        'keys exist.\n'
        'Accepted by the client (wire_assembler.dart _stateKeys) but not '
        'declared by the protocol (frame.rs STATE_PATCH_KEYS): $clientOnly\n'
        'Declared by the protocol but not accepted by the client: '
        '$protocolOnly\n'
        'The first list is data the client believes it can receive and nothing '
        'may ever send; the second is protocol data the client drops without '
        'saying so.');
  });
}

String _read(List<String> paths) {
  for (final p in paths) {
    final f = File(p);
    if (f.existsSync()) return f.readAsStringSync();
  }
  fail('could not find the file this test compares against; tried: '
      '${paths.join(', ')} (the test runs from the app package directory)');
}

/// Every string literal inside the bracketed list that follows [marker], with
/// line comments stripped first so a comment added inside the list does not
/// change the parsed keys.
Set<String> _keys(
    String src, String marker, String terminator, RegExp literal) {
  final at = src.indexOf(marker);
  if (at < 0) return const <String>{};
  final start = src.indexOf('[', at) >= 0 && marker.startsWith('pub')
      ? src.indexOf('[', at)
      : src.indexOf('{', at);
  final end = src.indexOf(terminator, start < 0 ? at : start);
  if (start < 0 || end < 0) return const <String>{};
  final body = src
      .substring(start, end)
      .split('\n')
      .map((l) => l.contains('//') ? l.substring(0, l.indexOf('//')) : l)
      .join('\n');
  return {
    for (final m in literal.allMatches(body)) m.group(1)!,
  };
}
