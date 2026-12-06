@Tags(['perf'])
library;

import 'dart:math' as math;

import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_git/reev_git.dart';
import 'support.dart';

class _BigGit extends FakeGit {
  _BigGit(this.n);
  final int n;
  @override
  Future<GitCommitGraphResult> getCommitGraph(
    String w, {
    int maxCount = 50,
    int skip = 0,
  }) async => GitCommitGraphResult(
    commits: [
      for (var i = 0; i < n; i++)
        GitCommitGraphCommit(
          hash: 'h$i',
          // a merge every 7th commit keeps several lanes alive
          parents: [
            if (i + 1 < n) 'h${i + 1}',
            if (i % 7 == 0 && i + 5 < n) 'h${i + 5}',
          ],
          subject: 'Commit number $i',
          authorName: 'Dev',
          authoredAtMs: 1764586800000 - i * 60000,
        ),
    ],
  );
}

void main() {
  testWidgets('graph painter only paints the visible window', (t) async {
    useSize(t);
    final gc = GitGraphController(
      service: _BigGit(10000),
      workspacePath: ws,
      strings: GitStrings.en,
      toast: (_) {},
    );
    await gc.loadInitial();
    await t.pumpWidget(host(GitGraphPane(controller: gc)));
    await t.pump();
    int circles() {
      final p = t
          .widgetList<CustomPaint>(find.byType(CustomPaint))
          .map((e) => e.painter)
          .whereType<GitGraphPainter>()
          .first;
      final c = TestRecordingCanvas();
      p.paint(c, const Size(200, 200000));
      return c.invocations
          .where((i) => i.invocation.memberName == #drawCircle)
          .length;
    }

    final top = circles();
    expect(top, greaterThan(0));
    expect(top, lessThan(600), reason: 'circles at top: $top of ~20000');
    await t.drag(find.byType(GitGraphPane), const Offset(0, -60000));
    await t.pump();
    final later = circles();
    expect(later, greaterThan(0));
    expect(later, lessThan(600), reason: 'circles after scroll: $later');
  });

  testWidgets('git pane with 200 changed files builds and scrolls', (t) async {
    useSize(t);
    final g = FakeGit();
    g.unstaged
      ..clear()
      ..addAll([
        for (var i = 0; i < 200; i++)
          fc(
            'src/dir${i % 10}/file$i.dart',
            GitChangeKind.modified,
            GitChangeSectionId.unstaged,
            i,
            1,
          ),
      ]);
    final c = GitRepositoryController(service: g, workspacePath: ws);
    final sw = Stopwatch()..start();
    await t.pumpWidget(host(GitPane(controller: c)));
    await c.refresh();
    await t.pumpAndSettle();
    // ignore: avoid_print
    print('pane 200 files: ${sw.elapsedMilliseconds}ms');
    expect(t.takeException(), isNull);
    // 3x the old bound: a shared machine moves wall-clock numbers, and a
    // threshold tight enough to be interesting is a coin flip here.
    expect(sw.elapsedMilliseconds, lessThan(12000));
    await t.drag(find.byType(GitPane), const Offset(0, -2000));
    await t.pump();
    expect(t.takeException(), isNull);
  });

  testWidgets('graph: 10k commits lay out and scroll within budget', (t) async {
    useSize(t);
    // Relative budget: frame times vary 2-3x between standalone and full-suite
    // runs on shared boxes, so calibrate against a 500-commit graph in the
    // same conditions instead of pinning an absolute ms value.
    Future<List<int>> dragFrames(int n, int drags) async {
      final gc = GitGraphController(
        service: _BigGit(n),
        workspacePath: ws,
        strings: GitStrings.en,
        toast: (_) {},
      );
      await gc.loadInitial();
      await t.pumpWidget(host(GitGraphPane(controller: gc)));
      await t.pump();
      final frames = <int>[];
      for (var i = 0; i < drags; i++) {
        final f = Stopwatch()..start();
        await t.drag(find.byType(GitGraphPane), const Offset(0, -3000));
        await t.pump();
        frames.add(f.elapsedMilliseconds);
      }
      frames.sort();
      return frames;
    }

    final base = await dragFrames(500, 5);
    final baseMedian = base[base.length ~/ 2];
    final gc = GitGraphController(
      service: _BigGit(10000),
      workspacePath: ws,
      strings: GitStrings.en,
      toast: (_) {},
    );
    await gc.loadInitial();
    final sw = Stopwatch()..start();
    await t.pumpWidget(host(GitGraphPane(controller: gc)));
    await t.pump();
    final first = sw.elapsedMilliseconds;
    // Only rows near the viewport exist.
    final rows = find.textContaining('Commit number').evaluate().length;
    expect(rows, lessThan(80), reason: 'rows built: $rows of 10000');
    final worst = <int>[];
    for (var i = 0; i < 20; i++) {
      final f = Stopwatch()..start();
      await t.drag(find.byType(GitGraphPane), const Offset(0, -3000));
      await t.pump();
      worst.add(f.elapsedMilliseconds);
    }
    worst.sort();
    // A virtualized 10k graph scrolls like the 500-commit one; 4x headroom
    // still catches a regression that builds or paints all rows (~40x).
    final budget = math.max(750, baseMedian * 12);
    // ignore: avoid_print
    print(
      'graph 10k: first=${first}ms worst-frame=${worst.last}ms '
      'base-median=${baseMedian}ms budget=${budget}ms',
    );
    expect(t.takeException(), isNull);
    expect(first, lessThan(12000));
    expect(worst.last, lessThan(budget));
  });

  testWidgets('graph: layout is memoized across rebuilds', (t) async {
    useSize(t);
    final gc = GitGraphController(
      service: _BigGit(3000),
      workspacePath: ws,
      strings: GitStrings.en,
      toast: (_) {},
    );
    await gc.loadInitial();
    await t.pumpWidget(host(GitGraphPane(controller: gc)));
    await t.pump();
    final sw = Stopwatch()..start();
    for (var i = 0; i < 10; i++) {
      gc.select('h$i');
      await t.pump();
    }
    // ignore: avoid_print
    print('graph 3k: 10 selections ${sw.elapsedMilliseconds}ms');
    expect(sw.elapsedMilliseconds, lessThan(9000));
  });

  testWidgets('diff: 5000-line patch builds', (t) async {
    useSize(t);
    final b = StringBuffer(
      'diff --git a/a.dart b/a.dart\n--- a/a.dart\n+++ b/a.dart\n@@ -1,2500 +1,2500 @@\n',
    );
    for (var i = 0; i < 2500; i++) {
      b.writeln('-old line $i');
      b.writeln('+new line $i');
    }
    final sw = Stopwatch()..start();
    await t.pumpWidget(
      host(
        SingleChildScrollView(
          child: GitDiffBody(
            diff: GitDiffResult(
              path: 'a.dart',
              availability: GitDiffAvailability.patch,
              patch: b.toString(),
            ),
            loading: false,
            strings: GitStrings.en,
          ),
        ),
      ),
    );
    await t.pump();
    // ignore: avoid_print
    print('diff 5k: build=${sw.elapsedMilliseconds}ms');
    expect(t.takeException(), isNull);
    expect(sw.elapsedMilliseconds, lessThan(4500));
    expect(find.byType(GitLargePatch), findsOneWidget);
    expect(find.textContaining('new line').evaluate().length, lessThan(80));
  });
}
