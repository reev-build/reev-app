@Tags(['perf'])
library;

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_git/reev_git.dart';
import 'support.dart';

void main() {
  testWidgets('pane with 10k changed files', (t) async {
    useSize(t);
    final g = FakeGit();
    g.unstaged
      ..clear()
      ..addAll([
        for (var i = 0; i < 10000; i++)
          fc(
            'src/d${i % 50}/file$i.dart',
            GitChangeKind.modified,
            GitChangeSectionId.unstaged,
            i % 90,
            1,
          ),
      ]);
    final c = GitRepositoryController(service: g, workspacePath: ws);
    final sw = Stopwatch()..start();
    await t.pumpWidget(host(GitPane(controller: c)));
    await c.refresh();
    await t.pumpAndSettle();
    final build = sw.elapsedMilliseconds;
    final built = find.textContaining('.dart').evaluate().length;
    // ignore: avoid_print
    print('pane 10k files: ${build}ms, file rows built: $built');
    expect(t.takeException(), isNull);
    expect(build, lessThan(12000));
    expect(built, lessThan(400), reason: 'rows built: $built of 10000');
  });

  testWidgets('diff: 1000 long wrapping lines (below the large-patch cut)', (
    t,
  ) async {
    useSize(t);
    final b = StringBuffer(
      'diff --git a/a.md b/a.md\n--- a/a.md\n+++ b/a.md\n@@ -1,500 +1,500 @@\n',
    );
    final long = List.filled(18, 'wrapping words in a long line').join(' ');
    for (var i = 0; i < 500; i++) {
      b.writeln('-old $i $long');
      b.writeln('+new $i $long');
    }
    final patch = b.toString();
    final sw = Stopwatch()..start();
    await t.pumpWidget(
      host(
        SingleChildScrollView(
          child: GitDiffBody(
            diff: GitDiffResult(
              path: 'a.md',
              availability: GitDiffAvailability.patch,
              patch: patch,
            ),
            loading: false,
            strings: GitStrings.en,
          ),
        ),
      ),
    );
    await t.pump();
    // ignore: avoid_print
    print(
      'diff 1k wrapped lines (${patch.length} chars): ${sw.elapsedMilliseconds}ms large=${patch.length > largePatchChars}',
    );
    expect(t.takeException(), isNull);
    expect(sw.elapsedMilliseconds, lessThan(9000));
  });

  testWidgets('diff: 60 long wrapping lines in the regular viewer', (t) async {
    useSize(t);
    final b = StringBuffer(
      'diff --git a/a.md b/a.md\n--- a/a.md\n+++ b/a.md\n@@ -1,30 +1,30 @@\n',
    );
    final long = List.filled(
      18,
      'كلمات تلتف في سطر طويل جدا wrapping',
    ).join(' ');
    for (var i = 0; i < 30; i++) {
      b.writeln('-old $i $long');
      b.writeln('+new $i $long');
    }
    final patch = b.toString();
    expect(patch.length, lessThan(largePatchChars));
    final sw = Stopwatch()..start();
    await t.pumpWidget(
      host(
        SingleChildScrollView(
          child: GitDiffBody(
            diff: GitDiffResult(
              path: 'a.md',
              availability: GitDiffAvailability.patch,
              patch: patch,
            ),
            loading: false,
            strings: GitStrings.ar,
          ),
        ),
        rtl: true,
        scale: 2,
      ),
    );
    await t.pump();
    // ignore: avoid_print
    print('diff 60 wrapped ar 2x: ${sw.elapsedMilliseconds}ms');
    expect(t.takeException(), isNull);
    expect(sw.elapsedMilliseconds, lessThan(6000));
  });
}
