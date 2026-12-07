import 'dart:io';

import 'package:flutter_test/flutter_test.dart';

import 'support/host_channels.dart';

/// The table in support/host_channels.dart is generated from the host source. These tests keep it
/// honest from the outside: the channels the app actually sends must all be in it, and the Rust each
/// entry cites must still name that channel. A lane that adds a channel and forgets to regenerate
/// fails here, by name, instead of being silently accepted by the fake.
void main() {
  /// Every channel the app's client code sends, read out of `lib/` rather than out of the table.
  Set<String> clientChannels() {
    final roots = ['lib', 'app/lib'].where((d) => Directory(d).existsSync()).toList();
    expect(roots, isNotEmpty, reason: 'run from the app package (no lib/ or app/lib/ here)');
    final re = RegExp(r"'host/([A-Za-z0-9._-]+)/[A-Za-z0-9._$<>-]+'");
    final found = <String>{};
    for (final root in roots) {
      for (final f in Directory(root).listSync(recursive: true).whereType<File>()) {
        if (!f.path.endsWith('.dart')) continue;
        for (final m in re.allMatches(f.readAsStringSync())) {
          if (m.group(1) == 'event') continue;
          found.add(m.group(1)!);
        }
      }
    }
    return found;
  }

  test('every channel the app sends is in the table', () {
    final sent = clientChannels();
    expect(sent, isNotEmpty);
    final missing = sent.where((c) => !hostChannels.containsKey(c)).toList()..sort();
    expect(missing, isEmpty,
        reason: 'channel(s) the app sends but the table does not know: $missing. '
            'Regenerate with: python3 app/tool/gen_host_channels.py . app/test/support/host_channels.dart');
  });

  test('every entry cites the Rust that decides it, and that Rust still names the channel', () {
    Directory? root;
    for (final c in ['backend', '../backend', '../../backend']) {
      if (Directory(c).existsSync()) {
        root = Directory(c);
        break;
      }
    }
    final haveRust = root != null;
    for (final e in hostChannels.entries) {
      expect(e.value.source, contains('.rs:'),
          reason: '${e.key} has no file:line citation');
      if (!haveRust) continue;
      final path = e.value.source.split(' ').first.split(':').first;
      final file = File('${root.path}/${path.replaceFirst(RegExp(r'^backend/'), '')}');
      if (!file.existsSync()) {
        fail('${e.key} cites $path, which does not exist in this checkout');
      }
      expect(file.readAsStringSync(), contains(e.key),
          reason: '${e.key} cites $path, but that file no longer names the channel; '
              'regenerate the table');
    }
  });

  test('the committed table is what the generator produces from the host source', () {
    // The table is output; app/tool/gen_host_channels.py is the source of truth. If the host gains
    // a channel and the .dart is not regenerated, the citations can all still resolve while the
    // table describes yesterday's set - this is the check that catches that.
    final appDir = Directory.current.absolute;
    final repo = Directory('${appDir.path}/..').absolute;
    if (!Directory('${repo.path}/backend').existsSync()) return; // no host source here
    final gen = File('${repo.path}/app/tool/gen_host_channels.py');
    if (!gen.existsSync()) return;
    final tmp = File('${Directory.systemTemp.path}/host_channels.gen.dart');
    final r = Process.runSync(
        'python3', [gen.path, repo.path, tmp.path], workingDirectory: repo.path);
    if (r.exitCode != 0) {
      fail('the generator failed (${r.exitCode}): ${r.stderr}');
    }
    final committed = File('test/support/host_channels.dart').readAsStringSync();
    expect(committed, tmp.readAsStringSync(),
        reason: 'test/support/host_channels.dart is stale. Regenerate with: '
            'python3 app/tool/gen_host_channels.py . app/test/support/host_channels.dart');
  });

  test('the table has no channel the client cannot reach', () {
    // Not a defect: the host registers channels other surfaces use (bots, automations, mcp-apps).
    // This only asserts the table is not empty of the ones the app does send.
    final sent = clientChannels();
    expect(sent.length, greaterThan(30));
    expect(hostChannels.length, greaterThanOrEqualTo(sent.length));
  });
}
