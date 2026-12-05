import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_git/reev_git.dart';
import 'support.dart';

class FakeWtBig implements GitWorktreeService {
  FakeWtBig(this.n);
  final int n;
  @override
  Future<List<GitWorktree>> listWorktrees(String w) async => [
        for (var i = 0; i < n; i++)
          GitWorktree(
            path: '/work/repo-w$i',
            head: 'aaaaaa$i',
            branch: 'w/$i',
            isMain: i == 0,
          ),
      ];
  @override
  Future<void> addWorktree(String w, String path,
          {required String branch, bool createBranch = true}) async {}
  @override
  Future<void> removeWorktree(String w, String path,
      {bool force = false}) async {}
}

class FakeConflictsBig implements GitConflictService {
  FakeConflictsBig(this.n);
  final int n;
  @override
  Future<List<GitConflictFile>> listConflicts(String w) async =>
      [GitConflictFile(path: 'lib/a.dart', hunkCount: n, resolvedCount: 0)];
  @override
  Future<List<GitConflictHunk>> getConflictHunks(String w, String p) async => [
        for (var i = 0; i < n; i++)
          GitConflictHunk(
            index: i,
            oursText: 'ours $i;',
            theirsText: 'theirs $i;',
            oursLabel: 'HEAD',
            theirsLabel: 'feature/x',
          ),
      ];
  @override
  Future<void> resolveHunk(String w, String p, int h, GitConflictChoice c,
      {String? manualText}) async {}
  @override
  Future<void> markResolved(String w, String p) async {}
}

void main() {
  testWidgets('worktree sheet: 2000 worktrees build a screen of rows',
      (t) async {
    useSize(t);
    final c = GitWorktreeController(
      service: FakeWtBig(2000),
      workspacePath: '/work/repo',
      strings: GitStrings.en,
    );
    await c.refresh();
    await t.pumpWidget(host(
      GitWorktreeSheetBody(controller: c, strings: GitStrings.en, onOpen: (_) {}),
    ));
    await t.pump();
    await t.pump();
    final rows = t
        .widgetList<ReevPillRow>(find.byType(ReevPillRow))
        .length;
    expect(rows, lessThan(40), reason: '$rows rows built for 2000 worktrees');
    expect(find.textContaining('w/0'), findsWidgets);
    expect(find.textContaining('w/1999'), findsNothing);
    // The new-branch field sits after the data rows; with 2000 rows it is
    // off screen and not built (that is the laziness).
  });

  testWidgets('worktree sheet: a few worktrees all build (content-sized)',
      (t) async {
    useSize(t);
    final c = GitWorktreeController(
      service: FakeWtBig(3),
      workspacePath: '/work/repo',
      strings: GitStrings.en,
    );
    await c.refresh();
    await t.pumpWidget(host(
      GitWorktreeSheetBody(controller: c, strings: GitStrings.en, onOpen: (_) {}),
    ));
    await t.pump();
    await t.pump();
    expect(find.byType(ReevPillRow), findsNWidgets(3));
    expect(find.textContaining('w/2'), findsOneWidget);
    // Content-sized path: the new-branch field after the rows still builds.
    expect(find.byType(TextField), findsOneWidget);
  });

  testWidgets('conflict file view: 2000 hunks build a screen of cards',
      (t) async {
    useSize(t);
    final c = GitConflictController(
      service: FakeConflictsBig(2000),
      workspacePath: ws,
      strings: GitStrings.en,
      toast: (_) {},
    );
    await t.pumpWidget(host(GitConflictFileView(controller: c)));
    await c.refresh();
    await c.open('lib/a.dart');
    await t.pump();
    await t.pump();
    final heads = find.text('HEAD').evaluate().length;
    expect(heads, lessThan(40), reason: '$heads hunk cards built for 2000');
    expect(find.text('ours 0;'), findsOneWidget);
    expect(find.text('ours 1999;'), findsNothing);
  });

  testWidgets('conflict file view: a few hunks all build (content-sized)',
      (t) async {
    useSize(t);
    final c = GitConflictController(
      service: FakeConflictsBig(2),
      workspacePath: ws,
      strings: GitStrings.en,
      toast: (_) {},
    );
    await t.pumpWidget(host(GitConflictFileView(controller: c)));
    await c.refresh();
    await c.open('lib/a.dart');
    await t.pump();
    await t.pump();
    expect(find.text('ours 0;'), findsOneWidget);
    expect(find.text('ours 1;'), findsOneWidget);
  });
}
