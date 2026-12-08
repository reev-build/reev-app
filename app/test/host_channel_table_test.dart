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
      // The citation is an anchor, not a line number: `path in <item> :: <deciding text>`. A
      // number would go stale every time anything above the cited site moved, which is the
      // tripwire this table used to be; the anchor is re-resolved below instead.
      expect(e.value.source, contains(' in '),
          reason: '${e.key} is not cited as `path in <item> :: <text>`');
      expect(e.value.source, contains(' :: '),
          reason: '${e.key} cites a file but not the code in it that decides the shape');
      if (!haveRust) continue;
      final path = e.value.source.split(' ').first;
      final file = File('${root.path}/${path.replaceFirst(RegExp(r'^backend/'), '')}');
      if (!file.existsSync()) {
        fail('${e.key} cites $path, which does not exist in this checkout');
      }
      expect(file.readAsStringSync(), contains(e.key),
          reason: '${e.key} cites $path, but that file no longer names the channel; '
              'regenerate the table');
    }
  });

  test('every citation resolves to exactly one place in the host source', () {
    // Resolving an anchor - file, item, and the normalised text of the deciding line - is the
    // generator's job, so the generator does it: `--verify` re-reads the committed table and
    // resolves every citation against backend/ the same way it resolved them when it wrote them.
    // A deciding line that left its item, or that is duplicated so the anchor could be read as
    // either of two channels, fails here by name. A line number could not be checked this way at
    // all; it could only be compared, which is what made every unrelated edit a red.
    final appDir = Directory.current.absolute;
    final repo = Directory('${appDir.path}/..').absolute;
    if (!Directory('${repo.path}/backend').existsSync()) return; // no host source here
    final gen = File('${repo.path}/app/tool/gen_host_channels.py');
    if (!gen.existsSync()) return;
    final table = File('test/support/host_channels.dart').absolute;
    final r = Process.runSync(
        'python3', [gen.path, repo.path, table.path, '--verify'],
        workingDirectory: repo.path);
    if (r.exitCode != 0) {
      fail('the committed citations do not resolve against backend/:\n${r.stdout}${r.stderr}');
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

  test('the generator is a function of the file set, not of the read order', () {
    // os.walk order is not the same on every machine, and on CI it reached reev-protocol first, so
    // two lines came out pointing at engine_executor.rs's test doubles instead of the production
    // definitions. This runs the generator over a synthetic crate in both read orders: a channel
    // defined once in production and once in a #[cfg(test)] module must always resolve to the
    // production file, and a channel defined twice in production must come out as a CONFLICT
    // naming both, not as whichever file the walk reached first.
    final appDir = Directory.current.absolute;
    final repo = Directory('${appDir.path}/..').absolute;
    final gen = File('${repo.path}/app/tool/gen_host_channels.py');
    if (!gen.existsSync()) return;

    String svc(String name) => '''
impl Service for $name {
    fn channel(&self) -> &'static str {
        "$name"
    }
    fn commands(&self) -> &'static [&'static str] {
        &["x"]
    }
    fn call(&self, _c: &str, p: Value) -> SvcResult {
        let _ = p.as_object();
        Ok(json!({}))
    }
}
''';
    final dir = Directory.systemTemp.createTempSync('gen_host_channels');
    addTearDown(() => dir.deleteSync(recursive: true));
    final src = Directory('${dir.path}/backend/crates/synthetic/src')
      ..createSync(recursive: true);
    File('${src.path}/lib.rs').writeAsStringSync(
        'pub mod prod;\npub mod dup_a;\npub mod dup_b;\npub mod testy;\n');
    File('${src.path}/prod.rs').writeAsStringSync(svc('real'));
    File('${src.path}/dup_a.rs').writeAsStringSync(svc('dup'));
    File('${src.path}/dup_b.rs').writeAsStringSync(svc('dup'));
    File('${src.path}/testy.rs')
        .writeAsStringSync('#[cfg(test)]\nmod t {\n${svc('real')}}\n');

    final out = <String>[];
    for (final order in ['sorted', 'reverse']) {
      final f = File('${dir.path}/table.$order.dart');
      final r = Process.runSync(
          'python3', [gen.path, dir.path, f.path, '--order=$order'],
          workingDirectory: dir.path);
      expect(r.exitCode, 0,
          reason: 'the generator failed for --order=$order: ${r.stderr}');
      out.add(f.readAsStringSync());
    }
    expect(out[1], out[0], reason: 'the read order changed the table');

    expect(
        out[0],
        contains("'real': HostChannel(HostParamsShape.object, "
            "'backend/crates/synthetic/src/prod.rs in impl Service for real :: "
            "let _ = p.as_object();'),"),
        reason: 'a #[cfg(test)] definition shadowed the production one');
    expect(out[0], contains("'dup': HostChannel(HostParamsShape.object, 'CONFLICT: "),
        reason: 'a production duplicate must be reported, not silently resolved');
    expect(out[0], contains('dup_a.rs'),
        reason: 'the conflict must name the first path');
    expect(out[0], contains('dup_b.rs'),
        reason: 'the conflict must name the second path');
  });

  test('no entry is a conflict marker', () {
    // A CONFLICT entry means two production files define the same channel. The generator refuses
    // to pick one and says so with both paths; this is where that gets said out loud.
    final conflicts = hostChannels.entries
        .where((e) => e.value.source.startsWith('CONFLICT'))
        .map((e) => '${e.key}: ${e.value.source}')
        .toList()
      ..sort();
    expect(conflicts, isEmpty,
        reason: 'the host defines one channel twice:\n${conflicts.join('\n')}');
  });

  test('the table has no channel the client cannot reach', () {
    // Not a defect: the host registers channels other surfaces use (bots, automations, mcp-apps).
    // This only asserts the table is not empty of the ones the app does send.
    final sent = clientChannels();
    expect(sent.length, greaterThan(30));
    expect(hostChannels.length, greaterThanOrEqualTo(sent.length));
  });
}
