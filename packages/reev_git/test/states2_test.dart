import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_git/reev_git.dart';
import 'support.dart';

const _longAr =
    'لا يوجد اتصال بالإنترنت الآن، تعذر الوصول إلى المستودع البعيد. تحقق من الشبكة ثم أعد المحاولة.';

/// Every call fails like a dropped connection.
class _AllFail implements GitService {
  @override
  dynamic noSuchMethod(Invocation i) => throw Exception(_longAr);
}

class _ConflictFail implements GitConflictService {
  @override
  dynamic noSuchMethod(Invocation i) => throw Exception(_longAr);
}

class _ConflictNone implements GitConflictService {
  @override
  Future<List<GitConflictFile>> listConflicts(String w) async => [];
  @override
  dynamic noSuchMethod(Invocation i) => throw Exception(_longAr);
}

String _bigPatch() {
  final b = StringBuffer(
    'diff --git a/a.dart b/a.dart\n--- a/a.dart\n+++ b/a.dart\n@@ -1,2500 +1,2500 @@\n',
  );
  for (var i = 0; i < 2500; i++) {
    b.writeln('-old line $i');
    b.writeln('+new line $i');
  }
  return b.toString();
}

void main() {
  for (final rtl in [false, true]) {
    final tag = rtl ? 'rtl' : 'ltr';
    final s = rtl ? GitStrings.ar : GitStrings.en;
    Widget wrap(Widget w, {double scale = 1}) => host(
      Directionality(
        textDirection: rtl ? TextDirection.rtl : TextDirection.ltr,
        child: w,
      ),
      rtl: rtl,
      scale: scale,
    );

    for (final scale in [1.0, 2.0]) {
      testWidgets('pane offline $tag x$scale', (t) async {
        useSize(t);
        final c = GitRepositoryController(
          service: _AllFail(),
          workspacePath: ws,
        );
        await t.pumpWidget(wrap(GitPane(controller: c), scale: scale));
        await c.refresh();
        await t.pumpAndSettle();
        expect(t.takeException(), isNull);
        if (scale == 1) {
          await expectLater(
            find.byType(MaterialApp),
            matchesGoldenFile('goldens/state_pane_offline_$tag.png'),
          );
        }
      });

      for (final kind in ['error', 'empty']) {
        testWidgets('conflicts $kind $tag x$scale', (t) async {
          useSize(t);
          late GitConflictController c;
          await t.pumpWidget(
            wrap(
              Builder(
                builder: (ctx) {
                  c = GitConflictController(
                    service: kind == 'error'
                        ? _ConflictFail()
                        : _ConflictNone(),
                    workspacePath: ws,
                    strings: s,
                    toast: (_) {},
                  );
                  return GitConflictList(controller: c);
                },
              ),
              scale: scale,
            ),
          );
          await c.refresh();
          await t.pumpAndSettle();
          expect(t.takeException(), isNull);
          if (scale == 1) {
            await expectLater(
              find.byType(MaterialApp),
              matchesGoldenFile('goldens/state_conflicts_${kind}_$tag.png'),
            );
          }
        });
      }

      testWidgets('history error $tag x$scale', (t) async {
        useSize(t);
        final gc = GitGraphController(
          service: _AllFail(),
          workspacePath: ws,
          strings: s,
          toast: (_) {},
        );
        await gc.loadInitial();
        await t.pumpWidget(
          wrap(
            SingleChildScrollView(child: GitHistoryView(controller: gc)),
            scale: scale,
          ),
        );
        await t.pumpAndSettle();
        expect(t.takeException(), isNull);
        if (scale == 1) {
          await expectLater(
            find.byType(MaterialApp),
            matchesGoldenFile('goldens/state_history_error_$tag.png'),
          );
        }
      });
    }

    testWidgets('large patch label and golden $tag', (t) async {
      useSize(t);
      final h = t.ensureSemantics();
      await t.pumpWidget(
        wrap(
          SingleChildScrollView(
            child: GitDiffBody(
              diff: GitDiffResult(
                path: 'a.dart',
                availability: GitDiffAvailability.patch,
                patch: _bigPatch(),
              ),
              loading: false,
              strings: s,
            ),
          ),
        ),
      );
      await t.pump();
      expect(find.bySemanticsLabel(RegExp('5')), findsWidgets);
      expect(
        find.bySemanticsLabel(s.t('git.diff.largePatch', {'n': '5,004'})),
        findsNothing,
      ); // Western digits, no grouping
      expect(
        find.bySemanticsLabel(s.t('git.diff.largePatch', {'n': '5005'})),
        findsOneWidget,
      );
      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/large_patch_$tag.png'),
      );
      h.dispose();
    });

    testWidgets('keyboard tab order is top to bottom: worktree $tag', (
      t,
    ) async {
      useSize(t);
      final c = GitWorktreeController(
        service: _WtOk(),
        workspacePath: '/work/repo',
        strings: s,
      );
      await t.pumpWidget(
        wrap(
          Material(
            child: GitWorktreeSheetBody(
              controller: c,
              strings: s,
              onOpen: (_) {},
            ),
          ),
        ),
      );
      await c.refresh();
      await t.pumpAndSettle();
      final ys = <double>[];
      for (var i = 0; i < 8; i++) {
        await t.sendKeyEvent(LogicalKeyboardKey.tab);
        await t.pump();
        final f = FocusManager.instance.primaryFocus;
        if (f?.context != null && f!.rect.height > 0) ys.add(f.rect.top);
      }
      expect(ys.length, greaterThan(3), reason: 'focus never moved: $ys');
      expectOrderedThenWrap(ys);
    });

    testWidgets('keyboard tab order: conflict file $tag', (t) async {
      useSize(t);
      final svc = FakeConflicts();
      late GitConflictController c;
      await t.pumpWidget(
        wrap(
          Builder(
            builder: (ctx) {
              c = GitConflictController(
                service: svc,
                workspacePath: ws,
                strings: s,
                toast: (_) {},
              );
              return GitConflictFileView(controller: c);
            },
          ),
        ),
      );
      await c.refresh();
      await c.open(c.files.first.path);
      await t.pumpAndSettle();
      final ys = <double>[];
      for (var i = 0; i < 14; i++) {
        await t.sendKeyEvent(LogicalKeyboardKey.tab);
        await t.pump();
        final f = FocusManager.instance.primaryFocus;
        if (f?.context != null && f!.rect.height > 0) ys.add(f.rect.top);
      }
      expect(ys.length, greaterThan(2), reason: 'focus never moved: $ys');
      // Rows of buttons may share a y; never jump up the page by a screen.
      expectOrderedThenWrap(ys);
    });

    testWidgets('keyboard tab order: graph $tag', (t) async {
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
      final ys = <double>[];
      for (var i = 0; i < 8; i++) {
        await t.sendKeyEvent(LogicalKeyboardKey.tab);
        await t.pump();
        final f = FocusManager.instance.primaryFocus;
        if (f?.context != null && f!.rect.height > 0) ys.add(f.rect.top);
      }
      expect(ys.length, greaterThan(2), reason: 'focus never moved: $ys');
      expectOrderedThenWrap(ys);
    });
  }
}

class _WtOk implements GitWorktreeService {
  @override
  Future<List<GitWorktree>> listWorktrees(String w) async => const [
    GitWorktree(
      path: '/work/repo',
      head: 'aaaaaaa1',
      branch: 'main',
      isMain: true,
    ),
    GitWorktree(path: '/work/repo-a', head: 'bbbbbbb2', branch: 'a'),
    GitWorktree(path: '/work/repo-b', head: 'ccccccc3', branch: 'b'),
  ];
  @override
  Future<void> addWorktree(
    String w,
    String p, {
    required String branch,
    bool createBranch = true,
  }) async {}
  @override
  Future<void> removeWorktree(String w, String p, {bool force = false}) async {}
}

/// Focus moves down the page, and when it runs out it wraps to the first stop.
void expectOrderedThenWrap(List<double> ys) {
  for (var i = 1; i < ys.length; i++) {
    if (ys[i] < ys[i - 1] - 1) {
      expect(
        ys[i],
        ys.first,
        reason: 'wrap must return to the first stop: $ys',
      );
      return;
    }
  }
}
