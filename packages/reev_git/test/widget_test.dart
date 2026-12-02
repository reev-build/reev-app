import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_git/reev_git.dart';
import 'support.dart';

void main() {
  for (final dark in [false, true]) {
    for (final rtl in [false, true]) {
      final tag = '${dark ? 'dark' : 'light'}_${rtl ? 'rtl' : 'ltr'}';
      Widget wrap(Widget w, {double scale = 1}) => host(
        Directionality(
          textDirection: rtl ? TextDirection.rtl : TextDirection.ltr,
          child: w,
        ),
        dark: dark,
        rtl: rtl,
        scale: scale,
      );

      testWidgets('pane $tag', (t) async {
        useSize(t);
        final c = GitRepositoryController(
          service: FakeGit(),
          workspacePath: ws,
        );
        await t.pumpWidget(wrap(GitPane(controller: c)));
        await c.refresh();
        await t.pumpAndSettle();
        await expectLater(
          find.byType(GitPane),
          matchesGoldenFile('goldens/pane_$tag.png'),
        );
        expect(t.takeException(), isNull);
      });

      testWidgets('pane expanded diff $tag', (t) async {
        useSize(t);
        final c = GitRepositoryController(
          service: FakeGit(),
          workspacePath: ws,
        );
        await t.pumpWidget(
          wrap(
            GitPane(
              controller: c,
              actions: GitFileActions(onOpenFile: (_) {}),
            ),
          ),
        );
        await c.refresh();
        await t.pumpAndSettle();
        await t.tap(find.text('main.dart'));
        await t.pumpAndSettle();
        await expectLater(
          find.byType(GitPane),
          matchesGoldenFile('goldens/pane_diff_$tag.png'),
        );
        expect(t.takeException(), isNull);
      });

      testWidgets('pane 2.0x no overflow $tag', (t) async {
        useSize(t);
        final c = GitRepositoryController(
          service: FakeGit(),
          workspacePath: ws,
        );
        await t.pumpWidget(wrap(GitPane(controller: c), scale: 2));
        await c.refresh();
        await t.pumpAndSettle();
        expect(t.takeException(), isNull);
      });

      testWidgets('commit dialog $tag', (t) async {
        useSize(t);
        final g = FakeGit();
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
        await expectLater(
          find.byType(GitCommitDialog),
          matchesGoldenFile('goldens/commit_$tag.png'),
        );
        await ac.generateMessage();
        await t.pumpAndSettle();
        expect(find.text('feat: port git UI'), findsOneWidget);
        expect(t.takeException(), isNull);
      });

      testWidgets('push dialog error $tag', (t) async {
        useSize(t);
        final g = FakeGit()
          ..pushError = 'remote: permission denied\nfatal: unable to access';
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
            scale: 1,
          ),
        );
        ac.openPushDialog();
        await t.pumpAndSettle();
        await expectLater(
          find.byType(GitPushDialog),
          matchesGoldenFile('goldens/push_$tag.png'),
        );
        await ac.submitPush();
        await t.pumpAndSettle();
        await expectLater(
          find.byType(GitPushDialog),
          matchesGoldenFile('goldens/push_error_$tag.png'),
        );
        expect(t.takeException(), isNull);
      });

      testWidgets('branch picker $tag', (t) async {
        useSize(t);
        final g = FakeGit();
        await t.pumpWidget(
          wrap(
            Center(
              child: GitBranchSwitcher(
                service: g,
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
        await expectLater(
          find.byType(MaterialApp),
          matchesGoldenFile('goldens/picker_$tag.png'),
        );
        expect(t.takeException(), isNull);
      });

      testWidgets('graph $tag', (t) async {
        useSize(t, const Size(430, 932));
        final gc = GitGraphController(
          service: FakeGit(),
          workspacePath: ws,
          strings: GitStrings.en,
          toast: (_) {},
        );
        await gc.loadInitial();
        gc.select('c3');
        await t.pumpWidget(wrap(GitGraphPane(controller: gc)));
        await t.pumpAndSettle();
        await expectLater(
          find.byType(GitGraphPane),
          matchesGoldenFile('goldens/graph_$tag.png'),
        );
        expect(t.takeException(), isNull);
      });
    }
  }

  for (final dark in [false, true]) {
    final tag = '${dark ? 'dark' : 'light'}_rtl_2x';
    Widget wrap(Widget w) => host(
      Directionality(textDirection: TextDirection.rtl, child: w),
      dark: dark,
      rtl: true,
      scale: 2,
    );

    testWidgets('commit dialog $tag', (t) async {
      useSize(t, const Size(412, 915));
      final g = FakeGit();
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
      await expectLater(
        find.byType(GitCommitDialog),
        matchesGoldenFile('goldens/commit_$tag.png'),
      );
      expect(t.takeException(), isNull);
    });

    testWidgets('push dialog long branch $tag', (t) async {
      useSize(t, const Size(412, 915));
      final g = FakeGit();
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
              ac.updateSummary(longSummary);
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
      ac.openPushDialog();
      await t.pumpAndSettle();
      await expectLater(
        find.byType(GitPushDialog),
        matchesGoldenFile('goldens/push_longbranch_$tag.png'),
      );
      expect(t.takeException(), isNull);
    });

    testWidgets('picker $tag', (t) async {
      useSize(t, const Size(412, 915));
      await t.pumpWidget(
        wrap(
          Center(
            child: GitBranchSwitcher(
              service: FakeGit(),
              workspacePath: ws,
              summary: longSummary,
              dirtyFileCount: 3,
              onRefreshGit: () {},
              onOpenGraph: () {},
            ),
          ),
        ),
      );
      await expectLater(
        find.byType(GitBranchSwitcher),
        matchesGoldenFile('goldens/trigger_longbranch_$tag.png'),
      );
      await t.tap(find.byType(GitBranchSwitcher));
      await t.pumpAndSettle();
      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/picker_$tag.png'),
      );
      expect(t.takeException(), isNull);
    });
  }

  testWidgets('arabic filename keeps extension attached', (t) async {
    useSize(t);
    final c = GitRepositoryController(service: FakeGit(), workspacePath: ws);
    await t.pumpWidget(host(GitPane(controller: c), rtl: true));
    await c.refresh();
    await t.pumpAndSettle();
    expect(find.text('تقرير.pdf'), findsOneWidget);
  });

  testWidgets('push error is a pure LTR island (no localized prefix)', (
    t,
  ) async {
    useSize(t);
    final g = FakeGit()..pushError = 'remote: denied';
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
        rtl: true,
      ),
    );
    ac.openPushDialog();
    await t.pumpAndSettle();
    await ac.submitPush();
    await t.pumpAndSettle();
    expect(ac.pushError, 'remote: denied');
    expect(find.textContaining('فشل الدفع:'), findsNothing);
  });

  testWidgets('file name offset is independent of count width', (t) async {
    useSize(t);
    final c = GitRepositoryController(service: FakeGit(), workspacePath: ws);
    await t.pumpWidget(host(GitPane(controller: c)));
    await c.refresh();
    await t.pumpAndSettle();
    final a = t.getTopLeft(find.text('main.dart')).dx;
    final b = t.getTopLeft(find.text('new_file.dart')).dx;
    expect(a, b); // +2 -1 vs +40 -0
  });

  for (final sz in phoneSizes) {
    testWidgets(
      'pane no overflow at ${sz.width.toInt()}x${sz.height.toInt()} 2.0x rtl',
      (t) async {
        useSize(t, sz);
        final c = GitRepositoryController(
          service: FakeGit(),
          workspacePath: ws,
        );
        await t.pumpWidget(host(GitPane(controller: c), rtl: true, scale: 2));
        await c.refresh();
        await t.pumpAndSettle();
        expect(t.takeException(), isNull);
      },
    );
  }

  testWidgets('open file action fires from expanded diff header', (t) async {
    useSize(t);
    GitFileChange? opened;
    final c = GitRepositoryController(service: FakeGit(), workspacePath: ws);
    await t.pumpWidget(
      host(
        GitPane(
          controller: c,
          actions: GitFileActions(onOpenFile: (ch) => opened = ch),
        ),
      ),
    );
    await c.refresh();
    await t.pumpAndSettle();
    expect(find.byIcon(Icons.open_in_new), findsNothing);
    await t.tap(find.text('main.dart'));
    await t.pumpAndSettle();
    await t.tap(find.byIcon(Icons.open_in_new));
    expect(opened?.workspaceRelativePath, 'lib/main.dart');
  });

  testWidgets('graph dialog opens with refresh and close', (t) async {
    useSize(t, const Size(430, 932));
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
              onPressed: () => showGitGraphDialog(context: ctx, controller: gc),
            ),
          ),
        ),
      ),
    );
    await t.tap(find.text('open'));
    await t.pumpAndSettle();
    expect(find.byType(GitGraphPane), findsOneWidget);
    expect(find.byTooltip('Refresh Git Graph'), findsOneWidget);
    await expectLater(
      find.byType(MaterialApp),
      matchesGoldenFile('goldens/graph_dialog_light_ltr.png'),
    );
    await t.tap(find.byTooltip('Refresh Git Graph'));
    await t.pumpAndSettle();
    expect(t.takeException(), isNull);
  });

  for (final rtl in [false, true]) {
    testWidgets('graph commit detail with refs ${rtl ? 'rtl' : 'ltr'}', (
      t,
    ) async {
      useSize(t, const Size(430, 932));
      final gc = GitGraphController(
        service: FakeGit(),
        workspacePath: ws,
        strings: GitStrings.en,
        toast: (_) {},
      );
      await gc.loadInitial();
      gc.select('a1');
      await t.pumpWidget(
        host(
          Directionality(
            textDirection: rtl ? TextDirection.rtl : TextDirection.ltr,
            child: GitGraphPane(controller: gc),
          ),
          rtl: rtl,
        ),
      );
      await t.pumpAndSettle();
      await expectLater(
        find.byType(GitGraphPane),
        matchesGoldenFile(
          'goldens/graph_detail_refs_${rtl ? 'rtl' : 'ltr'}.png',
        ),
      );
      expect(t.takeException(), isNull);
    });
  }

  testWidgets('create dialog and keyboard', (t) async {
    useSize(t);
    final g = FakeGit();
    await t.pumpWidget(
      host(
        Center(
          child: GitBranchSwitcher(
            service: g,
            workspacePath: ws,
            summary: summary,
            dirtyFileCount: 0,
            onRefreshGit: () {},
          ),
        ),
      ),
    );
    await t.tap(find.byType(GitBranchSwitcher));
    await t.pumpAndSettle();
    await t.tap(find.textContaining('main'));
    await t.pumpAndSettle();
    expect(g.calls, contains('switch:main'));
    await t.pump(const Duration(seconds: 5));
    await t.pumpAndSettle();
  });

  testWidgets('no stray BackdropFilter in pane', (t) async {
    useSize(t);
    final c = GitRepositoryController(service: FakeGit(), workspacePath: ws);
    await t.pumpWidget(host(GitPane(controller: c)));
    await c.refresh();
    await t.pumpAndSettle();
    expect(find.byType(BackdropFilter), findsNothing);
  });
}
