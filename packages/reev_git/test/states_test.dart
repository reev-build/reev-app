import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_git/reev_git.dart';
import 'support.dart';

const _longAr =
    'تعذر الاتصال بالخادم أثناء قراءة سجل المستودع الطويل جدا، تحقق من الشبكة ثم أعد المحاولة بعد قليل لو سمحت';

class _Err extends FakeGit {
  @override
  Future<GitCommitGraphResult> getCommitGraph(
    String w, {
    int maxCount = 50,
    int skip = 0,
  }) async => throw Exception(_longAr);
}

class _Empty extends FakeGit {
  @override
  Future<GitCommitGraphResult> getCommitGraph(
    String w, {
    int maxCount = 50,
    int skip = 0,
  }) async => const GitCommitGraphResult(commits: []);
}

class _BlameErr implements GitBlameService {
  _BlameErr(this.empty);
  final bool empty;
  @override
  Future<List<GitBlameLine>> blame(String w, String p, {String? rev}) async {
    if (empty) return [];
    throw Exception(_longAr);
  }
}

class _WtErr implements GitWorktreeService {
  _WtErr(this.empty);
  final bool empty;
  @override
  Future<List<GitWorktree>> listWorktrees(String w) async =>
      empty ? [] : throw Exception(_longAr);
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

void main() {
  for (final rtl in [false, true]) {
    final tag = rtl ? 'rtl' : 'ltr';
    final s = rtl ? GitStrings.ar : GitStrings.en;
    Widget wrap(Widget w) => host(
      Directionality(
        textDirection: rtl ? TextDirection.rtl : TextDirection.ltr,
        child: w,
      ),
      rtl: rtl,
    );
    for (final scale in [1.0, 2.0]) {
      for (final kind in ['error', 'empty']) {
        testWidgets('graph $kind $tag x$scale', (t) async {
          useSize(t);
          final gc = GitGraphController(
            service: kind == 'error' ? _Err() : _Empty(),
            workspacePath: ws,
            strings: s,
            toast: (_) {},
          );
          await gc.loadInitial();
          await t.pumpWidget(wrap(GitGraphPane(controller: gc)));
          await t.pumpAndSettle();
          expect(t.takeException(), isNull);
          if (scale == 1) {
            await expectLater(
              find.byType(MaterialApp),
              matchesGoldenFile('goldens/state_graph_${kind}_$tag.png'),
            );
          }
        });
        testWidgets('blame $kind $tag x$scale', (t) async {
          useSize(t);
          t.platformDispatcher.textScaleFactorTestValue = scale;
          addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
          final c = GitBlameController(
            service: _BlameErr(kind == 'empty'),
            workspacePath: ws,
            strings: s,
          );
          await t.pumpWidget(wrap(GitBlameView(controller: c, strings: s)));
          await c.load('a.dart');
          await t.pumpAndSettle();
          expect(t.takeException(), isNull);
          if (scale == 1) {
            await expectLater(
              find.byType(MaterialApp),
              matchesGoldenFile('goldens/state_blame_${kind}_$tag.png'),
            );
          }
        });
        testWidgets('worktree $kind $tag x$scale', (t) async {
          useSize(t);
          t.platformDispatcher.textScaleFactorTestValue = scale;
          addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
          final c = GitWorktreeController(
            service: _WtErr(kind == 'empty'),
            workspacePath: ws,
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
          expect(t.takeException(), isNull);
          if (scale == 1) {
            await expectLater(
              find.byType(MaterialApp),
              matchesGoldenFile('goldens/state_worktree_${kind}_$tag.png'),
            );
          }
        });
      }
    }
  }
}
