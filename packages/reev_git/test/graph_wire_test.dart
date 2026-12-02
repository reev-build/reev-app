import 'package:flutter_test/flutter_test.dart';
import 'package:reev_git/reev_git.dart';
import 'support.dart';

/// Server-side model of `getCommitGraph` (git.rs): `--skip`, `--max-count+1`,
/// maxCount clamped to 1..200, records in the exact wire shape.
class _Server {
  _Server(this.total);
  final int total;
  final calls = <Map<String, Object?>>[];
  Future<Object?> call(String method, Map<String, Object?> p) async {
    expect(method, 'getCommitGraph');
    calls.add(p);
    final max = ((p['maxCount'] as int?) ?? 100).clamp(1, 200);
    var skip = (p['skip'] as int?) ?? 0;
    final after = p['afterHash'] as String?;
    if (after != null) {
      if (!RegExp(r'^[0-9a-f]{4,64}$').hasMatch(after)) {
        throw Exception('fault.git.failed: bad cursor');
      }
      skip = int.parse(after, radix: 16) + 1; // linear history
    }
    final end = (skip + max + 1).clamp(0, total);
    final out = <Map<String, Object?>>[];
    for (var i = skip; i < end; i++) {
      out.add({
        'hash': _h(i),
        'parents': [
          if (i + 1 < total) _h(i + 1),
          if (i % 9 == 0 && i + 4 < total) _h(i + 4),
        ],
        'refs': [
          if (i == 0) {'name': 'HEAD', 'kind': 'head'},
          if (i == 0) {'name': 'main', 'kind': 'branch'},
          if (i % 5000 == 0 && i > 0) {'name': 'v$i', 'kind': 'tag'},
          if (i == 3) {'name': 'origin/main', 'kind': 'remote'},
        ],
        'subject': 'Commit $i',
        'authorName': i % 4 == 0 ? null : 'Dev',
        'authoredAtMs': 1764586800000 - i * 1000,
      });
    }
    return {'commits': out.take(max).toList(), 'hasMore': out.length > max};
  }
}

class _Wire extends FakeGit implements GitGraphCursorService {
  _Wire(this.server);
  final _Server server;
  @override
  Future<GitCommitGraphResult> getCommitGraphAfter(
    String w, {
    required String afterHash,
    int maxCount = 50,
  }) => getCommitGraphViaChannel(
    server.call,
    w,
    maxCount: maxCount,
    afterHash: afterHash,
  );
  @override
  Future<GitCommitGraphResult> getCommitGraph(
    String w, {
    int maxCount = 50,
    int skip = 0,
  }) =>
      getCommitGraphViaChannel(server.call, w, maxCount: maxCount, skip: skip);
}

void main() {
  test('parse wire records, kinds and nulls', () async {
    final r = await _Wire(_Server(10)).getCommitGraph('/r', maxCount: 5);
    expect(r.commits.length, 5);
    expect(r.hasMore, isTrue);
    expect(r.commits.first.refs.map((e) => e.kind), [
      GitCommitGraphRefKind.head,
      GitCommitGraphRefKind.branch,
    ]);
    expect(r.commits[3].refs.single.kind, GitCommitGraphRefKind.remote);
    expect(r.commits[1].authorName, 'Dev');
    expect(r.commits[0].authorName, isNull);
    expect(parseGitCommitGraph(null).commits, isEmpty);
    expect(
      parseGitCommitGraph({
        'commits': [
          1,
          {'hash': 'a'},
        ],
      }).commits.length,
      1,
    );
  });

  test('maxCount is clamped to the backend cap of 200', () async {
    final s = _Server(1000);
    await getCommitGraphViaChannel(s.call, '/r', maxCount: 5000);
    expect(s.calls.single['maxCount'], 200);
  });

  test('50k commits page to the end with no gaps or duplicates', () async {
    final s = _Server(50000);
    final gc = GitGraphController(
      service: _Wire(s),
      workspacePath: ws,
      strings: GitStrings.en,
      toast: (_) {},
    );
    final sw = Stopwatch()..start();
    await gc.loadInitial();
    var guard = 0;
    while (gc.hasMore && guard++ < 1000) {
      await gc.loadMore();
    }
    expect(gc.errorMessage, isNull);
    expect(gc.hasMore, isFalse);
    expect(gc.commits.length, 50000);
    expect(gc.commits.map((c) => c.hash).toSet().length, 50000);
    expect(gc.commits[49999].hash, _h(49999));
    expect(s.calls.every((c) => (c['maxCount'] as int) <= 200), isTrue);
    expect(s.calls.length, 250, reason: 'page size should be the 200 cap');
    // ignore: avoid_print
    print(
      '50k paged in ${sw.elapsedMilliseconds}ms over ${s.calls.length} calls',
    );
    final l = Stopwatch()..start();
    final layout = layoutGitGraph(gc.commits);
    // ignore: avoid_print
    print('50k layout ${l.elapsedMilliseconds}ms lanes=${layout.laneCount}');
    expect(layout.rows.length, 50000);
  });

  test('cursor paging: afterHash sent, no skip, 50k with no gaps', () async {
    final s = _Server(50000);
    final gc = GitGraphController(
      service: _Wire(s),
      workspacePath: ws,
      strings: GitStrings.en,
      toast: (_) {},
      useCursor: true,
    );
    await gc.loadInitial();
    while (gc.hasMore) {
      await gc.loadMore();
    }
    expect(gc.commits.length, 50000);
    expect(gc.commits.map((c) => c.hash).toSet().length, 50000);
    final paged = s.calls.skip(1);
    expect(
      paged.every((c) => c.containsKey('afterHash') && !c.containsKey('skip')),
      isTrue,
    );
    expect(
      s.calls.first.containsKey('skip'),
      isTrue,
      reason: 'first page has no cursor',
    );
    expect(paged.first['afterHash'], _h(199));
  });

  test('unknown cursor falls back to skip once and keeps paging', () async {
    final s = _Server(1000);
    final bad = _BadCursor(s);
    final gc = GitGraphController(
      service: bad,
      workspacePath: ws,
      strings: GitStrings.en,
      toast: (_) {},
      useCursor: true,
    );
    await gc.loadInitial();
    while (gc.hasMore) {
      await gc.loadMore();
    }
    expect(gc.errorMessage, isNull);
    expect(gc.commits.length, 1000);
    expect(gc.useCursor, isFalse);
    expect(bad.cursorTries, 1);
  });

  test('non-hex cursor is never sent (falls back to skip)', () async {
    final s = _Server(300);
    await getCommitGraphViaChannel(
      s.call,
      '/r',
      afterHash: 'zz-not-hex',
      skip: 7,
    );
    expect(s.calls.single.containsKey('afterHash'), isFalse);
    expect(s.calls.single['skip'], 7);
    expect(isValidGitCursor('abcd'), isTrue);
    expect(isValidGitCursor('abc'), isFalse);
    expect(isValidGitCursor('a' * 65), isFalse);
  });

  test('default controller never uses the cursor (multi-ref safe)', () async {
    final s = _Server(500);
    final gc = GitGraphController(
      service: _Wire(s),
      workspacePath: ws,
      strings: GitStrings.en,
      toast: (_) {},
    );
    await gc.loadInitial();
    while (gc.hasMore) {
      await gc.loadMore();
    }
    expect(s.calls.every((c) => !c.containsKey('afterHash')), isTrue);
    expect(gc.commits.length, 500);
  });
}

class _BadCursor extends _Wire {
  _BadCursor(super.server);
  int cursorTries = 0;
  @override
  Future<GitCommitGraphResult> getCommitGraphAfter(
    String w, {
    required String afterHash,
    int maxCount = 50,
  }) async {
    cursorTries++;
    throw Exception('fault.git.failed: unknown commit');
  }
}

String _h(int i) => i.toRadixString(16).padLeft(8, '0');
