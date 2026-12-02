import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_git/reev_git.dart';
import 'support.dart';

/// End-to-end flow against the mock services: open repo -> graph -> commit
/// detail -> conflict resolve -> commit. Runs in English and Arabic.
void main() {
  for (final rtl in [false, true]) {
    final tag = rtl ? 'ar' : 'en';

    testWidgets('full git flow $tag', (t) async {
      useSize(t);
      Widget wrap(Widget w) => host(
        Directionality(
          textDirection: rtl ? TextDirection.rtl : TextDirection.ltr,
          child: w,
        ),
        rtl: rtl,
      );

      // 1. Open repo.
      final g = FakeGit();
      final repo = GitRepositoryController(service: g, workspacePath: ws);
      await t.pumpWidget(wrap(GitPane(controller: repo)));
      await repo.refresh();
      await t.pumpAndSettle();
      expect(repo.summary.branchName, 'feature/git-ui');
      expect(find.text('main.dart'), findsOneWidget);
      expect(t.takeException(), isNull);

      // 2. Graph -> 3. commit detail.
      late GitGraphController gc;
      await t.pumpWidget(
        wrap(
          Builder(
            builder: (ctx) {
              gc = GitGraphController(
                service: g,
                workspacePath: ws,
                strings: GitStrings.of(ctx),
                toast: (_) {},
              );
              return GitGraphPane(controller: gc);
            },
          ),
        ),
      );
      await gc.loadInitial();
      await t.pumpAndSettle();
      expect(gc.commits.length, 4);
      await t.tap(find.text('Add commit dialog'));
      await t.pumpAndSettle();
      expect(gc.selectedHash, 'b2');
      expect(find.byType(GitGraphCommitDetail), findsOneWidget);
      expect(t.takeException(), isNull);

      // 4. Conflict resolve.
      final svc = FakeConflicts();
      late GitConflictController cc;
      await t.pumpWidget(
        wrap(
          Builder(
            builder: (ctx) {
              cc = GitConflictController(
                service: svc,
                workspacePath: ws,
                strings: GitStrings.of(ctx),
                toast: (_) {},
              );
              return ListenableBuilder(
                listenable: cc,
                builder: (_, _) => cc.openPath == null
                    ? GitConflictList(controller: cc)
                    : GitConflictFileView(controller: cc),
              );
            },
          ),
        ),
      );
      await cc.refresh();
      await t.pumpAndSettle();
      await t.tap(find.byType(ReevPillRow).first);
      await t.pumpAndSettle();
      expect(cc.hunks.length, 2);
      await cc.choose(0, GitConflictChoice.ours);
      await cc.choose(1, GitConflictChoice.theirs);
      await t.pumpAndSettle();
      expect(cc.allHunksResolved, isTrue);
      expect(await cc.markResolved(), isTrue);
      expect(svc.calls, [
        'resolve:0:ours',
        'resolve:1:theirs',
        'mark:lib/main.dart',
      ]);
      expect(t.takeException(), isNull);

      // 5. Commit.
      late GitActionController ac;
      await t.pumpWidget(
        wrap(
          Builder(
            builder: (ctx) {
              ac = GitActionController(
                service: g,
                workspacePath: ws,
                strings: GitStrings.of(ctx),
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
      await t.pumpAndSettle();
      expect(find.byType(GitCommitDialog), findsOneWidget);
      ac.setCommitMessage('fix: resolve conflicts');
      await ac.commitAction();
      await t.pumpAndSettle();
      expect(g.calls, contains('commit:fix: resolve conflicts'));
      expect(ac.commitDialogOpen, isFalse);
      expect(t.takeException(), isNull);
    });
  }
}
