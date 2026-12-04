import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/files_ops.dart';

/// The commands the hub's one `file` channel serves. A command outside this
/// set has no handler, and a method built on any other channel has no channel.
const _hubFileCommands = {
  'read',
  'readTextFile',
  'writeTextFile',
  'createFile',
  'createDirectory',
  'deletePath',
  'rename',
  'stat',
  'readdir',
  'resolvePath',
  'checkFilesExist',
  'searchWorkspaceFiles',
  'listWorkspaceFilesLength',
  'createDefaultWorkspace',
  'ensureConversationWorkspace',
};

void main() {
  test('files channel wire shapes', () async {
    final calls = <String, Map<String, dynamic>>{};
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      calls[m] = p;
      return m.endsWith('readTextFile') ? {'content': 'hi'} : {};
    }

    final o = FilesOps(rpc);
    expect(await o.readText('/w/a.txt'), 'hi');
    await o.write('/w/a.txt', 'x');
    expect(calls['host/file/writeTextFile'], {'path': '/w/a.txt', 'content': 'x', 'overwrite': true});
    await o.create('/w/d', dir: true);
    expect(calls['host/file/createDirectory'], {'path': '/w/d'});
    await o.create('/w/f.txt', dir: false);
    expect(calls['host/file/createFile'], {'path': '/w/f.txt'});
    await o.rename('/w/a', '/w/b');
    expect(calls['host/file/rename'], {'path': '/w/a', 'newPath': '/w/b'});
    await o.delete('/w/b');
    expect(calls['host/file/deletePath'], {'path': '/w/b', 'recursive': true});
  });

  // The bug this guards: FilesOps built its methods on `host/files/$cmd` while
  // the hub has only `host/file/$cmd`. Saving from the files screen failed with
  // an unknown channel while the same operation worked one letter away.
  test('every FilesOps method rides the one file channel, on a real command',
      () async {
    final methods = <String>[];
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      methods.add(m);
      return m.endsWith('readTextFile') ? {'content': 'hi'} : {};
    }

    final o = FilesOps(rpc);
    await o.readText('/w/a.txt');
    await o.write('/w/a.txt', 'x');
    await o.create('/w/d', dir: true);
    await o.create('/w/f.txt', dir: false);
    await o.delete('/w/b');
    await o.rename('/w/a', '/w/b');

    expect(methods, hasLength(6));
    for (final m in methods) {
      expect(m, startsWith('host/file/'), reason: '$m is not on the file channel');
      expect(_hubFileCommands, contains(m.substring('host/file/'.length)),
          reason: '$m has no handler on the file channel');
    }
  });

  test('binary read returns null, not mojibake', () async {
    Future<Object?> rpc(String m, Map<String, dynamic> p) async =>
        {'isBinary': true};
    expect(await FilesOps(rpc).readText('/w/a.bin'), isNull);
  });

  test('paths and outside-root detection', () {
    expect(parentOf('/w/a/b.txt'), '/w/a');
    expect(parentOf('/a'), '/');
    expect(joinPath('/w/', 'x'), '/w/x');
    expect(isOutsideRootError('path is outside allowed roots'), isTrue);
    expect(isOutsideRootError('boom'), isFalse);
  });
}
