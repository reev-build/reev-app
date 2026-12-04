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

/// A whole-file read: the hub sets `revision` only when it read from offset 0
/// to the end.
Map<String, dynamic> wholeRead({String content = 'hi', String revision = 'rev-1'}) => {
      'path': '/w/a.txt',
      'content': content,
      'offset': 0,
      'bytesRead': content.length,
      'totalBytes': content.length,
      'truncated': false,
      'isBinary': false,
      'revision': revision,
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
    await o.createText('/w/new.txt', 'x');
    expect(calls['host/file/writeTextFile'], {'path': '/w/new.txt', 'content': 'x'});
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
    await o.createText('/w/new.txt', 'x');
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
        {'isBinary': true, 'content': ''};
    expect(await FilesOps(rpc).readText('/w/a.bin'), isNull);
  });

  // `writeTextFile` has no `overwrite` flag. Without `expectedRevision` the hub
  // writes create-only and answers "Path already exists: <path>" for a file
  // that is already there, which is how the save failed even after the channel
  // was fixed. The revision from the read is what makes it an edit.
  test('an edit of an existing file sends the revision from the read', () async {
    final calls = <Map<String, dynamic>>[];
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      calls.add({'method': m, ...p});
      return m.endsWith('readTextFile') ? wholeRead() : null;
    }

    final o = FilesOps(rpc);
    final read = await o.readTextFile('/w/a.txt');
    expect(read.isWholeTextFile, isTrue);
    expect(read.revision, 'rev-1');

    await o.save(read, 'hi there');
    final w = calls.last;
    expect(w['method'], 'host/file/writeTextFile');
    expect(w['path'], '/w/a.txt');
    expect(w['content'], 'hi there');
    expect(w['expectedRevision'], 'rev-1');
    expect(w.containsKey('overwrite'), isFalse,
        reason: 'the hub ignores an unknown param instead of rejecting it');
  });

  test('an edit with a stale revision fails and says so', () async {
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      if (m.endsWith('writeTextFile')) {
        throw Exception(
            'File changed since it was loaded; reload before saving: /w/a.txt');
      }
      return null;
    }

    const read = TextFileRead(
        path: '/w/a.txt',
        content: 'a',
        offset: 0,
        bytesRead: 1,
        totalBytes: 1,
        truncated: false,
        isBinary: false,
        revision: 'stale');
    await expectLater(FilesOps(rpc).save(read, 'b'),
        throwsA(predicate((e) => '$e'.contains('changed since'))));
  });

  // A truncated read carries no revision, so there is nothing to send and the
  // save must refuse instead of writing over the part that was never loaded.
  test('a partial read leaves no revision to send', () async {
    final writes = <Map<String, dynamic>>[];
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      if (m.endsWith('writeTextFile')) {
        writes.add(p);
        return null;
      }
      return {
        'path': '/w/big.txt',
        'content': 'first',
        'offset': 0,
        'bytesRead': 5,
        'totalBytes': 900,
        'truncated': true,
        'isBinary': false,
      };
    }

    final o = FilesOps(rpc);
    final read = await o.readTextFile('/w/big.txt');
    expect(read.truncated, isTrue);
    expect(read.revision, isNull);
    expect(read.isWholeTextFile, isFalse);

    await expectLater(
        o.save(read, 'first edited'), throwsA(isA<TextEditUnavailable>()));
    expect(writes, isEmpty, reason: 'a partial read must not write at all');
  });

  test('truncation is explicit, including on an empty or past-EOF read', () {
    // The hub omits nothing, but a read that does not cover the file must never
    // look complete: offset + bytesRead < totalBytes.
    final short = TextFileRead.fromWire(
        {'content': 'x', 'offset': 0, 'bytesRead': 1, 'totalBytes': 10});
    expect(short.truncated, isTrue);
    expect(short.revision, isNull);

    final empty = TextFileRead.fromWire(
        {'content': '', 'offset': 0, 'bytesRead': 0, 'totalBytes': 0});
    expect(empty.truncated, isFalse);
    expect(empty.isWholeTextFile, isFalse,
        reason: 'no revision came with it, so it cannot be saved back');

    final pastEof = TextFileRead.fromWire({
      'content': '',
      'offset': 40,
      'bytesRead': 0,
      'totalBytes': 40,
      'truncated': false,
    });
    expect(pastEof.offset, 40);
    expect(pastEof.revision, isNull);
  });

  test('paths and outside-root detection', () {
    expect(parentOf('/w/a/b.txt'), '/w/a');
    expect(parentOf('/a'), '/');
    expect(joinPath('/w/', 'x'), '/w/x');
    expect(isOutsideRootError('path is outside allowed roots'), isTrue);
    expect(isOutsideRootError('boom'), isFalse);
  });
}
