import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_git/reev_git.dart';
import 'support.dart';

/// Arabic, RTL, 2.0x text: every git screen, no overflow, golden per screen.
void main() {
  const s = GitStrings.ar;
  Widget wrap(Widget w) => host(
    Directionality(textDirection: TextDirection.rtl, child: w),
    rtl: true,
    scale: 2,
  );
  Future<void> shot(WidgetTester t, String n) async {
    await t.pumpAndSettle();
    expect(t.takeException(), isNull);
    await expectLater(
      find.byType(MaterialApp),
      matchesGoldenFile('goldens/ar2x_$n.png'),
    );
  }

  testWidgets('pane ar 2x', (t) async {
    useSize(t);
    final c = GitRepositoryController(service: FakeGit(), workspacePath: ws);
    await t.pumpWidget(wrap(GitPane(controller: c)));
    await c.refresh();
    await shot(t, 'pane');
  });

  testWidgets('graph ar 2x', (t) async {
    useSize(t);
    final gc = GitGraphController(
      service: FakeGit(),
      workspacePath: ws,
      strings: s,
      toast: (_) {},
    );
    await gc.loadInitial();
    await t.pumpWidget(wrap(GitGraphPane(controller: gc)));
    await shot(t, 'graph');
  });

  testWidgets('history ar 2x', (t) async {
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
    await shot(t, 'history');
  });

  for (final file in [false, true]) {
    testWidgets('conflict ${file ? 'file' : 'list'} ar 2x', (t) async {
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
      await shot(t, file ? 'conflict_file' : 'conflict_list');
    });
  }

  testWidgets('commit and push dialogs ar 2x', (t) async {
    useSize(t);
    final g = FakeGit()..pushError = 'remote: permission denied';
    late GitActionController ac;
    await t.pumpWidget(
      wrap(
        Builder(
          builder: (ctx) {
            ac = GitActionController(
              service: g,
              workspacePath: ws,
              strings: s,
              onRefreshGit: () {},
              toast: (_) {},
            );
            ac.updateSummary(summary);
            return Center(
              child: GitActionButton(
                controller: ac,
                service: g,
                workspacePath: ws,
                onRefreshGit: () {},
              ),
            );
          },
        ),
      ),
    );
    await ac.primaryPressed();
    await shot(t, 'commit');
  });

  testWidgets('branch picker ar 2x', (t) async {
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
    await shot(t, 'picker');
  });
}
