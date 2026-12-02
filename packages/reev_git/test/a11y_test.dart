import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_git/reev_git.dart';
import 'support.dart';

void main() {
  for (final scale in [1.0, 2.0]) {
    testWidgets('pane a11y guidelines at ${scale}x', (t) async {
      useSize(t);
      final h = t.ensureSemantics();
      final c = GitRepositoryController(service: FakeGit(), workspacePath: ws);
      await t.pumpWidget(host(GitPane(controller: c), scale: scale));
      await c.refresh();
      await t.pumpAndSettle();
      await expectLater(t, meetsGuideline(androidTapTargetGuideline));
      await expectLater(t, meetsGuideline(labeledTapTargetGuideline));
      expect(t.takeException(), isNull);
      h.dispose();
    });
  }

  for (final scale in [1.0, 2.0]) {
    testWidgets('graph a11y guidelines at ${scale}x', (t) async {
      useSize(t, const Size(430, 932));
      final h = t.ensureSemantics();
      final gc = GitGraphController(
        service: FakeGit(),
        workspacePath: ws,
        strings: GitStrings.en,
        toast: (_) {},
      );
      await gc.loadInitial();
      gc.select('c3');
      await t.pumpWidget(host(GitGraphPane(controller: gc), scale: scale));
      await t.pumpAndSettle();
      await expectLater(t, meetsGuideline(androidTapTargetGuideline));
      await expectLater(t, meetsGuideline(labeledTapTargetGuideline));
      h.dispose();
    });

    testWidgets('branch picker a11y at ${scale}x', (t) async {
      useSize(t);
      final h = t.ensureSemantics();
      await t.pumpWidget(
        host(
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
          scale: scale,
        ),
      );
      await t.tap(find.byType(GitBranchSwitcher));
      await t.pumpAndSettle();
      expect(
        t
            .getSemantics(find.byType(ReevPillRow).at(1))
            .flagsCollection
            .isSelected,
        isNotNull,
      );
      await expectLater(t, meetsGuideline(androidTapTargetGuideline));
      await expectLater(t, meetsGuideline(labeledTapTargetGuideline));
      h.dispose();
    });
  }

  for (final scale in [1.0, 2.0]) {
    testWidgets('commit and push dialogs a11y at ${scale}x', (t) async {
      useSize(t);
      final h = t.ensureSemantics();
      final g = FakeGit()..pushError = 'remote: permission denied';
      late GitActionController ac;
      await t.pumpWidget(
        host(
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
          scale: scale,
        ),
      );
      await ac.primaryPressed();
      await t.pumpAndSettle();
      expect(find.byType(GitCommitDialog), findsOneWidget);
      await expectLater(t, meetsGuideline(androidTapTargetGuideline));
      await expectLater(t, meetsGuideline(labeledTapTargetGuideline));
      h.dispose();
    });

    testWidgets('push error dialog a11y at ${scale}x', (t) async {
      useSize(t);
      final h = t.ensureSemantics();
      final g = FakeGit()..pushError = 'remote: permission denied';
      late GitActionController ac;
      await t.pumpWidget(
        host(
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
          scale: scale,
        ),
      );
      ac.openPushDialog();
      await t.pumpAndSettle();
      await ac.submitPush();
      await t.pumpAndSettle();
      expect(find.byType(GitPushDialog), findsOneWidget);
      await expectLater(t, meetsGuideline(androidTapTargetGuideline));
      await expectLater(t, meetsGuideline(labeledTapTargetGuideline));
      h.dispose();
    });

    testWidgets('graph dialog a11y at ${scale}x', (t) async {
      useSize(t, const Size(430, 932));
      final h = t.ensureSemantics();
      final gc = GitGraphController(
        service: FakeGit(),
        workspacePath: ws,
        strings: GitStrings.en,
        toast: (_) {},
      );
      await t.pumpWidget(
        host(
          Builder(
            builder: (ctx) => Center(
              child: ReevButton(
                label: 'open',
                onPressed: () =>
                    showGitGraphDialog(context: ctx, controller: gc),
              ),
            ),
          ),
          scale: scale,
        ),
      );
      await t.tap(find.text('open'));
      await t.pumpAndSettle();
      expect(find.byType(GitGraphPane), findsOneWidget);
      await expectLater(t, meetsGuideline(androidTapTargetGuideline));
      await expectLater(t, meetsGuideline(labeledTapTargetGuideline));
      h.dispose();
    });
  }
}
