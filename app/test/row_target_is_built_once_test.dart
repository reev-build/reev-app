// A row target is built in one place, wherever the command is sent from, and
// this test is what keeps it that way.
//
// The host resolves a target by the NUMERIC row id: reev-protocol/src/command.rs requires
// `payload.target.rowId` to be a u64 and answers proto.invalidPayload for anything else, before the
// engine ever sees the command. The projection keys rows by the string form of that id, so a target
// hand-built at a call site ships the string and is refused - which is exactly what the device showed
// ("editUserQuery rejected proto.invalidPayload"). Four sites had been written by hand and three of
// them were wrong; rowTarget() is now the one builder, and a fifth command must not add a fifth copy.
//
// The first version of this scan read Directory('lib') and so enforced the rule in app/lib and
// nowhere else, while packages/reev_state sends row-addressed calls of its own (the rewind preview
// and the rewind apply). It now reads the app's lib and every package's lib, and the builder itself
// lives in packages/reev_state beside the transport, so a package has one place to point at instead
// of copying the map.
//
// A scan that finds nothing would pass for the wrong reason, so it also asserts what it must see: the
// helper, the call sites that exist today, and the package file the wider root exists for.
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';

void main() {
  test('a row target is built by rowTarget, never hand-written at a call site', () {
    // CWD is the app package, so the app's lib is `lib` and every package's is
    // `../packages/<name>/lib`.
    final roots = <Directory>[
      Directory('lib'),
      for (final d in Directory('../packages').listSync().whereType<Directory>())
        if (Directory('${d.path}/lib').existsSync()) Directory('${d.path}/lib'),
    ];
    final files = [
      for (final root in roots)
        ...root
            .listSync(recursive: true)
            .whereType<File>()
            .where((f) => f.path.endsWith('.dart')),
    ];
    expect(files, isNotEmpty, reason: 'the scan must read the code, not an empty directory');
    expect(roots.length, greaterThan(10),
        reason: 'the scan must cover the packages as well as the app: '
            '${roots.map((r) => r.path).toList()}');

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
        reason: 'rowTarget is the one builder for a row target, in every package');
    // The violation is asserted before the counts: a hand-built target fails the
    // count assertion too, and a red that says "expected at least 7, got 6" hides
    // the line that has to move.
    expect(handBuilt, isEmpty,
        reason: 'a hand-built target sends the string row id and the host refuses it with '
            'proto.invalidPayload; build it with rowTarget instead: $handBuilt');
    expect(callSites.length, greaterThanOrEqualTo(7),
        reason: 'edit, fork, feedback, retry, the edit payload, and the two rewind '
            'calls in the transport all address a row: $callSites');
    // The wider root is only worth having if it actually reaches the package that
    // prompted it: a scan that missed this file would still satisfy the count above.
    expect(
      files.any((f) => f.path.endsWith('ws_conversation_transport.dart')),
      isTrue,
      reason: 'the scan must reach packages/reev_state, where a package sends a row target',
    );
  });
}
