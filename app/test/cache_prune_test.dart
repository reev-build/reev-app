// The cache cap: what it deletes, and the three things it must never delete.
//
// The instrument (storage_usage.dart) only measures. This is the half that acts,
// and the tests here are about the exclusions rather than the arithmetic: a trim
// that deletes a file a message points at turns a storage fix into lost data, and
// a trim that deletes a screenshot still being written turns it into a corrupted
// artifact. Both are cheap to get wrong and expensive to notice.
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/cache_prune.dart';

/// A host filesystem in a map: listings per directory, stats per file, deletes
/// that remove from both. Same method names and same response fields as the real
/// host/file/readdir, stat and deletePath.
class _FakeHost {
  final listings = <String, List<Map<String, Object?>>>{};
  final stats = <String, ({int size, int mtimeMs})>{};
  final deleted = <String>[];
  final contents = <String, String>{};
  int deleteFailures = 0;
  bool failReads = false;

  void file(String path, int size, int mtimeMs) {
    final dir = path.substring(0, path.lastIndexOf('/'));
    _ensureDir(dir);
    listings.putIfAbsent(dir, () => <Map<String, Object?>>[]).add({
      'path': path,
      'type': 'file',
    });
    stats[path] = (size: size, mtimeMs: mtimeMs);
  }

  /// A real readdir lists its subdirectories, so a recursive walk needs them.
  void _ensureDir(String dir) {
    final slash = dir.lastIndexOf('/');
    if (slash <= 0) return;
    final parent = dir.substring(0, slash);
    _ensureDir(parent);
    final l = listings.putIfAbsent(parent, () => <Map<String, Object?>>[]);
    if (!l.any((e) => e['path'] == dir)) {
      l.add({'path': dir, 'type': 'directory'});
    }
  }

  int get totalBytes => stats.values.fold<int>(0, (s, v) => s + v.size);

  Future<Object?> rpc(String method, Map<String, dynamic> params) async {
    final path = '${params['path']}';
    switch (method) {
      case 'host/file/readdir':
        return listings[path] ?? <Object?>[];
      case 'host/file/stat':
        final s = stats[path];
        if (s == null) throw StateError('no such file: $path');
        return {'size': s.size, 'mtimeMs': s.mtimeMs};
      case 'host/file/readFileRange':
        if (failReads) throw StateError('unreadable');
        final body = contents[path];
        if (body == null) throw StateError('no such file: $path');
        final bytes = utf8.encode(body);
        final off = (params['offset'] as num?)?.toInt() ?? 0;
        final len = (params['length'] as num?)?.toInt() ?? bytes.length;
        if (off >= bytes.length) {
          return {'path': path, 'dataBase64': '', 'bytesRead': 0};
        }
        final slice = bytes.sublist(off, (off + len).clamp(0, bytes.length));
        return {
          'path': path,
          'dataBase64': base64Encode(slice),
          'bytesRead': slice.length,
        };
      case 'host/file/deletePath':
        if (deleteFailures > 0) {
          deleteFailures--;
          throw StateError('denied');
        }
        if (!stats.containsKey(path)) return {'ok': false};
        deleted.add(path);
        stats.remove(path);
        for (final l in listings.values) {
          l.removeWhere((e) => e['path'] == path);
        }
        return {'ok': true};
    }
    throw StateError('unknown method $method');
  }
}

const _cache = '/cache';
const _files = '/files';
const _old = 1; // any mtime older than the ten-minute guard

void main() {
  test('trims to the cap oldest first, and reports one measurement before and '
      'after', () async {
    final host = _FakeHost();
    for (var i = 0; i < 5; i++) {
      host.file('$_cache/f$i.png', 100, _old + i);
    }
    final before = host.totalBytes;

    final r = await pruneCache(
      rpc: host.rpc,
      cacheDir: _cache,
      isReferenced: (_) => false,
      capBytes: 300,
      nowMs: 1000000,
    );

    expect(host.deleted, ['$_cache/f0.png', '$_cache/f1.png']);
    expect(r.deletedFiles, 2);
    expect(r.freedBytes, 200);
    expect(r.beforeBytes, before);
    expect(r.afterBytes, 300);
    expect(r.underCap, isTrue);
    expect(r.keptRecent, 0);
    expect(r.keptReferenced, 0);
  });

  test('a file written in the last ten minutes is never deleted, and the '
      'result says the cache is still over the cap', () async {
    final host = _FakeHost();
    host.file('$_cache/old-a.png', 100, _old);
    host.file('$_cache/old-b.png', 100, _old + 1);
    host.file('$_cache/fresh.png', 500, 1000000 - 60000); // a minute ago

    final r = await pruneCache(
      rpc: host.rpc,
      cacheDir: _cache,
      isReferenced: (_) => false,
      capBytes: 300,
      nowMs: 1000000,
    );

    expect(host.deleted, ['$_cache/old-a.png', '$_cache/old-b.png']);
    expect(host.deleted, isNot(contains('$_cache/fresh.png')));
    expect(r.keptRecent, 1);
    expect(r.afterBytes, 500);
    expect(r.underCap, isFalse);
  });

  test('a file a message still points at is never deleted', () async {
    final host = _FakeHost();
    host.file('$_cache/shot.png', 400, _old);
    host.file('$_cache/other.png', 400, _old + 1);

    final r = await pruneCache(
      rpc: host.rpc,
      cacheDir: _cache,
      isReferenced: (p) => p == '$_cache/shot.png',
      capBytes: 400,
      nowMs: 1000000,
    );

    expect(host.deleted, ['$_cache/other.png']);
    expect(host.deleted, isNot(contains('$_cache/shot.png')));
    expect(r.keptReferenced, 1);
    expect(r.afterBytes, 400);
  });

  test('anything under files/attachments is never deleted', () async {
    // The guard is a path prefix on the real attachments root, so this walks a
    // cache root that lives inside it: the case where a staged share or a
    // materialised attachment lands somewhere the prune can see.
    final host = _FakeHost();
    host.file('$_files/attachments/lease.pdf', 400, _old);
    host.file('$_files/attachments/photo.png', 400, _old + 1);

    final r = await pruneCache(
      rpc: host.rpc,
      cacheDir: '$_files/attachments',
      isReferenced: (_) => false,
      capBytes: 100,
      nowMs: 1000000,
      filesDir: _files,
    );

    expect(host.deleted, isEmpty);
    expect(r.keptReferenced, 2);
    expect(r.afterBytes, 800);
    expect(r.underCap, isFalse);
  });

  test('a delete the host refuses is counted, and the trim keeps going', () async {
    final host = _FakeHost();
    for (var i = 0; i < 4; i++) {
      host.file('$_cache/g$i.bin', 100, _old + i);
    }
    host.deleteFailures = 1;

    final r = await pruneCache(
      rpc: host.rpc,
      cacheDir: _cache,
      isReferenced: (_) => false,
      capBytes: 200,
      nowMs: 1000000,
    );

    expect(r.failedDeletes, 1);
    expect(r.deletedFiles, 2);
    expect(r.afterBytes, lessThanOrEqualTo(200));
  });

  test('a cache file a session line still points at is protected', () async {
    final host = _FakeHost();
    host.file('$_cache/shot-1.png', 500, _old);
    host.file('$_cache/shot-2.png', 500, _old + 1);
    host.file('$_files/agent/sessions/s1/messages.jsonl', 10, _old);
    host.contents['$_files/agent/sessions/s1/messages.jsonl'] =
        '{"kind":"userInput","media":["$_cache/shot-1.png"]}\n';

    final r = await pruneCacheOnBoot(
      rpc: host.rpc,
      filesDir: _files,
      cacheDir: _cache,
      capBytes: 600,
      nowMs: 1000000,
    );

    expect(r, isNotNull);
    expect(lastCachePruneUnverified.value, isFalse);
    // shot-1 is referenced, so the oldest deletable file is shot-2.
    expect(host.deleted, ['$_cache/shot-2.png']);
    expect(host.deleted, isNot(contains('$_cache/shot-1.png')));
  });

  test('an unreadable session store deletes nothing and says it could not check',
      () async {
    final host = _FakeHost();
    host.file('$_cache/a.png', 900, _old);
    host.file('$_files/agent/sessions/s1/messages.jsonl', 10, _old);
    host.contents['$_files/agent/sessions/s1/messages.jsonl'] = '{}\n';
    host.failReads = true;

    final r = await pruneCacheOnBoot(
      rpc: host.rpc,
      filesDir: _files,
      cacheDir: _cache,
      capBytes: 100,
      nowMs: 1000000,
    );

    expect(r, isNull);
    expect(lastCachePruneUnverified.value, isTrue);
    expect(host.deleted, isEmpty);
    expect(host.totalBytes, 910);
  });

  // The phone said "could not tell which files a message still uses" and gave
  // nothing else. A null with no reason is unfixable from a log, so every path
  // that leaves the question unanswered now says which call or which decode.
  test('an unanswerable attribution names the call that failed', () async {
    final host = _FakeHost();
    host.file('$_files/agent/sessions/s1/messages.jsonl', 10, _old);
    host.contents['$_files/agent/sessions/s1/messages.jsonl'] = '{}\n';
    host.failReads = true;

    final reasons = <String>[];
    final refs = await cacheReferences(
      rpc: host.rpc,
      sessionsDir: '$_files/agent/sessions',
      cacheDir: _cache,
      onUnanswered: reasons.add,
    );

    expect(refs, isNull);
    expect(reasons.single, contains('host/file/readFileRange'));
    expect(reasons.single, contains('messages.jsonl'),
        reason: 'the file, so a log names the transcript and not just the method');
    expect(reasons.single, contains('unreadable'),
        reason: 'the cause the host gave, not only the call');
  });

  test('a malformed listing is reported as a listing that was not a list',
      () async {
    final reasons = <String>[];
    final refs = await cacheReferences(
      rpc: (String m, Map<String, dynamic> p) async =>
          m == 'host/file/readdir' ? 'not a list' : null,
      sessionsDir: '/files/agent/sessions',
      cacheDir: '/cache',
      onUnanswered: reasons.add,
    );

    expect(refs, isNull);
    expect(reasons.single, contains('host/file/readdir(/files/agent/sessions)'));
    expect(reasons.single, contains('not a list'));
  });

  test('undecodable bytes are reported as a decode, not as an empty answer',
      () async {
    final reasons = <String>[];
    final refs = await cacheReferences(
      rpc: (String m, Map<String, dynamic> p) async {
        if (m == 'host/file/readdir') {
          return [
            {'path': '/files/agent/sessions/messages.jsonl', 'type': 'file'}
          ];
        }
        if (m == 'host/file/stat') return {'size': 3, 'mtimeMs': 1};
        return {'path': p['path'], 'dataBase64': '!!!', 'bytesRead': 3};
      },
      sessionsDir: '/files/agent/sessions',
      cacheDir: '/cache',
      onUnanswered: reasons.add,
    );

    expect(refs, isNull);
    expect(reasons.single, contains('decode('));
    expect(reasons.single, contains('messages.jsonl'));
  });

  test('the trim repeats while the app is up, and still keeps what is in use', () async {
    final h = _FakeHost();
    const cache = '/c';
    final now = DateTime.now().millisecondsSinceEpoch;
    for (var i = 0; i < 8; i++) {
      h.file('$cache/old$i.bin', 50 * 1024 * 1024, now - 3600 * 1000);
    }
    // Written a moment ago: inside the ten-minute in-use guard, so untouchable.
    h.file('$cache/fresh.bin', 50 * 1024 * 1024, now);

    var passes = 0;
    final t = startCacheTrim(
      rpc: (m, p) {
        if (m == 'host/file/readdir') passes++;
        return h.rpc(m, p);
      },
      filesDir: '/f',
      cacheDir: cache,
      interval: const Duration(milliseconds: 10),
    );
    await Future<void>.delayed(const Duration(milliseconds: 60));
    t.cancel();

    expect(passes, greaterThan(2),
        reason: 'the boot pass alone did nothing inside a session; this one has to keep running');
    expect(h.deleted, contains('$cache/old0.bin'));
    expect(h.deleted, isNot(contains('$cache/fresh.bin')),
        reason: 'a file written a moment ago is not cache yet');
  });
}
