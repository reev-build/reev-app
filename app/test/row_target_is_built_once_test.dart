// A row target is built in one place, and this test is what keeps it that way.
//
// The host resolves a target by the NUMERIC row id: reev-protocol/src/command.rs requires
// `payload.target.rowId` to be a u64 and answers proto.invalidPayload for anything else, before the
// engine ever sees the command. The projection keys rows by the string form of that id, so a target
// hand-built at a call site ships the string and is refused - which is exactly what the device showed
// ("editUserQuery rejected proto.invalidPayload"). Four sites had been written by hand and three of
// them were wrong; rowTarget() is now the one builder, and a fifth command must not add a fifth copy.
//
// A scan that finds nothing would pass for the wrong reason, so it also asserts what it must see: the
// helper, and at least the four call sites that exist today (edit, fork, feedback, retry).
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';

void main() {
  test('a row target is built by rowTarget, never hand-written at a call site', () {
    final files = Directory('lib')
        .listSync(recursive: true)
        .whereType<File>()
        .where((f) => f.path.endsWith('.dart'))
        .toList();
    expect(files, isNotEmpty, reason: 'the scan must read the app, not an empty directory');

    final handBuilt = <String>[];
    final callSites = <String>[];
    var helperDefinitions = 0;

    for (final f in files) {
      final lines = f.readAsStringSync().split('\n');
      for (var i = 0; i < lines.length; i++) {
        final line = lines[i];
        final at = '${f.path}:${i + 1}';
        if (line.contains('Map<String, dynamic> rowTarget(')) {
          helperDefinitions++;
        }
        // `'target': rowTarget(...)` is the only accepted shape.
        if (RegExp(r"'target'\s*:\s*rowTarget\(").hasMatch(line)) {
          callSites.add(at);
        }
        // A hand-built target: the map literal that ships the projection's string id.
        if (RegExp(r"'target'\s*:\s*\{").hasMatch(line)) {
          handBuilt.add('$at: ${line.trim()}');
        }
      }
    }

    expect(helperDefinitions, 1,
        reason: 'rowTarget is the one builder for a row target');
    expect(callSites.length, greaterThanOrEqualTo(4),
        reason: 'edit, fork, feedback and retry all address a row: $callSites');
    expect(handBuilt, isEmpty,
        reason: 'a hand-built target sends the string row id and the host refuses it with '
            'proto.invalidPayload; build it with rowTarget instead: $handBuilt');
  });
}
