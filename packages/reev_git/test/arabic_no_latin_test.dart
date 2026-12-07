// Every git surface, in Arabic, must draw Arabic.
//
// The git package carries its own strings table (GitStrings) rather than the
// app catalog, so a new label can be added in English and still look right in
// an English review. This walks the same surfaces the Arabic 2x goldens cover
// and fails on any Latin word that is not data: paths, branch names, diff
// code, hashes and the remote's own error text.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_git/reev_git.dart';
import 'package:reev_test_support/testing.dart';

import 'support.dart';

const _data = {
  // The repository and its branches: names, not prose.
  'repo', 'ws', 'feature', 'git', 'ui', 'origin', 'main', 'master', 'HEAD',
  // Paths and file names in the fixture.
  'lib', 'dart', 'new_file', 'docs',
  // Diff and code content.
  'diff', 'index', 'void', 'print', 'a', 'b',
  // The remote's own error text, carried as data.
  'remote', 'permission', 'denied',
  // The product's name, inside Arabic prose about it.
  'Git',
  // Commit authors, commit messages and branch names from the fixture: the
  // user's own history, not our prose.
  'Ahmed', 'Sara', 'Add', 'Initial', 'Merge', 'fix', 'final', 'new', 'old',
  'branch', 'commit', 'dialog', 'rtl', 'RTL',
  // File names and extensions the fixture lists.
  'file', 'assets', 'logo', 'md', 'pdf', 'png',
};

void main() {
  const s = stringsAr;
  Widget wrap(Widget w) => host(
    Directionality(textDirection: TextDirection.rtl, child: w),
    rtl: true,
  );
  void guard(WidgetTester t, String surface) => expectNoLatinProse(
    t,
    subject: find.byType(MaterialApp),
    allow: _data,
    reason: 'git/$surface in Arabic',
  );

  testWidgets('pane', (t) async {
    useSize(t);
    final c = GitRepositoryController(service: FakeGit(), workspacePath: ws);
    await t.pumpWidget(wrap(GitPane(controller: c)));
    await c.refresh();
    await t.pumpAndSettle();
    guard(t, 'pane');
  });

  testWidgets('graph', (t) async {
    useSize(t);
    final gc = GitGraphController(
      service: FakeGit(),
      workspacePath: ws,
      strings: s,
      toast: (_) {},
    );
    await gc.loadInitial();
    await t.pumpWidget(wrap(GitGraphPane(controller: gc)));
    await t.pumpAndSettle();
    guard(t, 'graph');
  });

  testWidgets('history', (t) async {
    useSize(t);
    final gc = GitGraphController(
      service: FakeGit(),
      workspacePath: ws,
      strings: s,
      toast: (_) {},
    );
    await gc.loadInitial();
    await t.pumpWidget(
      wrap(SingleChildScrollView(child: GitHistoryView(controller: gc))),
    );
    await t.pumpAndSettle();
    guard(t, 'history');
  });

  for (final file in [false, true]) {
    testWidgets('conflict ${file ? 'file' : 'list'}', (t) async {
      useSize(t);
      late GitConflictController c;
      await t.pumpWidget(
        wrap(
          Builder(
            builder: (ctx) {
              c = GitConflictController(
                service: FakeConflicts(),
                workspacePath: ws,
                strings: s,
                toast: (_) {},
              );
              return file
                  ? GitConflictFileView(controller: c)
                  : GitConflictList(controller: c);
            },
          ),
        ),
      );
      await c.refresh();
      if (file) await c.open(c.files.first.path);
      await t.pumpAndSettle();
      guard(t, file ? 'conflict_file' : 'conflict_list');
    });
  }

  testWidgets('branch picker', (t) async {
    useSize(t);
    await t.pumpWidget(
      wrap(
        Center(
          child: GitBranchSwitcher(
            service: FakeGit(),
            workspacePath: ws,
            summary: summary,
            dirtyFileCount: 3,
            onRefreshGit: () {},
            onOpenGraph: () {},
          ),
        ),
      ),
    );
    await t.tap(find.byType(GitBranchSwitcher));
    await t.pumpAndSettle();
    guard(t, 'branch picker');
  });
}
