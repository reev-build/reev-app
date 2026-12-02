import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_git/reev_git.dart';
import 'support.dart';

void main() {
  for (final rtl in [false, true]) {
    final tag = rtl ? 'rtl' : 'ltr';
    Widget wrap(Widget w) => host(
      Directionality(
        textDirection: rtl ? TextDirection.rtl : TextDirection.ltr,
        child: w,
      ),
      rtl: rtl,
    );

    testWidgets('conflict list and file flow $tag', (t) async {
      useSize(t);
      final h = t.ensureSemantics();
      final svc = FakeConflicts();
      late GitConflictController c;
      await t.pumpWidget(
        wrap(
          Builder(
            builder: (ctx) {
              c = GitConflictController(
                service: svc,
                workspacePath: ws,
                strings: GitStrings.of(ctx),
                toast: (_) {},
              );
              return ListenableBuilder(
                listenable: c,
                builder: (_, _) => c.openPath == null
                    ? GitConflictList(controller: c)
                    : GitConflictFileView(controller: c),
              );
            },
          ),
        ),
      );
      await c.refresh();
      await t.pumpAndSettle();
      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/conflict_list_$tag.png'),
      );
      await expectLater(t, meetsGuideline(iOSTapTargetGuideline));
      await t.tap(find.byType(ReevPillRow).first);
      await t.pumpAndSettle();
      expect(c.hunks.length, 2);
      expect(find.byType(ReevButton), findsWidgets);
      // Mark resolved disabled until all hunks chosen.
      expect(c.allHunksResolved, isFalse);
      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/conflict_file_$tag.png'),
      );
      await c.choose(0, GitConflictChoice.ours);
      await c.choose(1, GitConflictChoice.manual, manualText: 'print(both);');
      await t.pumpAndSettle();
      expect(svc.calls, ['resolve:0:ours', 'resolve:1:manual']);
      expect(c.allHunksResolved, isTrue);
      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/conflict_resolved_$tag.png'),
      );
      await expectLater(t, meetsGuideline(iOSTapTargetGuideline));
      await expectLater(t, meetsGuideline(labeledTapTargetGuideline));
      expect(await c.markResolved(), isTrue);
      expect(svc.calls.last, 'mark:lib/main.dart');
      expect(t.takeException(), isNull);
      h.dispose();
    });

    testWidgets('history view $tag', (t) async {
      useSize(t);
      final gc = GitGraphController(
        service: FakeGit(),
        workspacePath: ws,
        strings: GitStrings.en,
        toast: (_) {},
      );
      await gc.loadInitial();
      await t.pumpWidget(
        wrap(SingleChildScrollView(child: GitHistoryView(controller: gc))),
      );
      await t.pumpAndSettle();
      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/history_$tag.png'),
      );
      await t.tap(find.byType(ReevPillRow).at(1));
      await t.pumpAndSettle();
      expect(find.byType(GitGraphCommitDetail), findsOneWidget);
      expect(t.takeException(), isNull);
    });
  }

  testWidgets('conflict 2x text no overflow', (t) async {
    useSize(t);
    final svc = FakeConflicts();
    late GitConflictController c;
    await t.pumpWidget(
      host(
        Builder(
          builder: (ctx) {
            c = GitConflictController(
              service: svc,
              workspacePath: ws,
              strings: GitStrings.of(ctx),
              toast: (_) {},
            );
            return GitConflictFileView(controller: c);
          },
        ),
        scale: 2,
        rtl: true,
      ),
    );
    await c.open('lib/main.dart');
    await t.pumpAndSettle();
    expect(t.takeException(), isNull);
  });
}
