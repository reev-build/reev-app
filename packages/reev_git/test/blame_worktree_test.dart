import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_git/reev_git.dart';
import 'support.dart';

class FakeBlame implements GitBlameService {
  bool fail = false;

  /// A line far longer than the pane, so the row has to grow.
  bool long = false;
  @override
  Future<List<GitBlameLine>> blame(String w, String p, {String? rev}) async {
    if (fail) throw Exception('boom');
    return [
      for (var i = 1; i <= 5; i++)
        GitBlameLine(
          line: i,
          hash: i <= 3 ? 'a1b2c3d4e5f6' : '0000000000000000',
          author: i <= 3 ? 'Sara' : 'You',
          text: i == 2
              ? (long
                    ? '  final changes = await service.getChanges(workspacePath, '
                          'includeStaged: true, includeUntracked: true);'
                    : '  print("مرحبا");')
              : 'line $i',
          authoredAtMs: i <= 3 ? 1700000000000 : null,
          summary: i <= 3 ? 'إصلاح الشريط الجانبي' : '',
        ),
    ];
  }
}

class FakeWt implements GitWorktreeService {
  final calls = <String>[];
  final list = [
    const GitWorktree(
      path: '/work/repo',
      head: 'aaaaaaa1',
      branch: 'main',
      isMain: true,
    ),
    const GitWorktree(
      path: '/work/repo-feat',
      head: 'bbbbbbb2',
      branch: 'feat/x',
      isCurrent: true,
    ),
    const GitWorktree(path: '/work/repo-old', head: 'ccccccc3', branch: 'old'),
    const GitWorktree(path: '/work/repo-lock', head: 'ddddddd4', locked: true),
  ];
  @override
  Future<List<GitWorktree>> listWorktrees(String w) async => list;
  @override
  Future<void> addWorktree(
    String w,
    String path, {
    required String branch,
    bool createBranch = true,
  }) async => calls.add('add $path $branch $createBranch');
  @override
  Future<void> removeWorktree(
    String w,
    String path, {
    bool force = false,
  }) async => calls.add('remove $path $force');
}

void main() {
  test('groupBlame splits runs and chunks', () {
    final g = groupBlame(_sampleLines());
    expect(g.length, 2);
    expect(g.first.startLine, 1);
    expect(g.last.uncommitted, isTrue);
    final big = groupBlame([
      for (var i = 1; i <= 130; i++)
        GitBlameLine(line: i, hash: 'abc1234', author: 'a', text: 'x'),
    ]);
    expect(big.length, 3);
    expect(big[1].continued, isTrue);
  });

  test('validBranch and suggestPath', () async {
    expect(GitWorktreeController.validBranch('feat/x'), isTrue);
    expect(GitWorktreeController.validBranch('a b'), isFalse);
    expect(GitWorktreeController.validBranch('-x'), isFalse);
    expect(GitWorktreeController.validBranch('a..b'), isFalse);
    expect(GitWorktreeController.validBranch(''), isFalse);
    final c = GitWorktreeController(
      service: FakeWt(),
      workspacePath: '/work/repo',
      strings: GitStrings.en,
    );
    await c.refresh();
    expect(c.suggestPath('feat/y'), '/work/repo-feat-y');
  });

  test('controller add/remove and blame error', () async {
    final s = FakeWt();
    final c = GitWorktreeController(
      service: s,
      workspacePath: '/work/repo',
      strings: GitStrings.en,
    );
    await c.refresh();
    expect(c.worktrees.length, 4);
    expect(await c.add('n', createBranch: true), isTrue);
    await c.remove(c.worktrees[2]);
    expect(s.calls, ['add /work/repo-n n true', 'remove /work/repo-old false']);
    final b = FakeBlame()..fail = true;
    final bc = GitBlameController(
      service: b,
      workspacePath: '/r',
      strings: GitStrings.en,
    );
    await bc.load('a.dart');
    expect(bc.errorMessage, contains('Blame failed'));
  });

  for (final rtl in [false, true]) {
    final tag = rtl ? 'rtl' : 'ltr';
    Widget wrap(Widget w) => host(
      Directionality(
        textDirection: rtl ? TextDirection.rtl : TextDirection.ltr,
        child: w,
      ),
      rtl: rtl,
    );
    for (final useW in [390, 412, 430])
      for (final scale in [1.0, 2.0]) {
        testWidgets('blame $tag x$scale $useW', (t) async {
          fixedSize(t, useW);
          t.platformDispatcher.textScaleFactorTestValue = scale;
          addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
          final h = t.ensureSemantics();
          final opened = <String>[];
          final c = GitBlameController(
            service: FakeBlame(),
            workspacePath: '/r',
            strings: rtl ? GitStrings.ar : GitStrings.en,
          );
          await t.pumpWidget(
            wrap(
              GitBlameView(
                controller: c,
                strings: c.strings,
                onOpenCommit: opened.add,
              ),
            ),
          );
          await c.load('lib/a.dart');
          await t.pumpAndSettle();
          expect(t.takeException(), isNull);
          if (scale == 1.0) {
            await expectLater(
              find.byType(MaterialApp),
              matchesGoldenFile('goldens/blame_${tag}_${useW}.png'),
            );
            await expectLater(t, meetsGuideline(iOSTapTargetGuideline));
            await t.tap(find.byType(InkWell).first);
            expect(opened, ['a1b2c3d4e5f6']);
          }
          h.dispose();
        });
        testWidgets('worktree sheet $tag x$scale $useW', (t) async {
          fixedSize(t, useW);
          t.platformDispatcher.textScaleFactorTestValue = scale;
          addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
          final h = t.ensureSemantics();
          final svc = FakeWt();
          final c = GitWorktreeController(
            service: svc,
            workspacePath: '/work/repo',
            strings: rtl ? GitStrings.ar : GitStrings.en,
          );
          await t.pumpWidget(
            wrap(
              Material(
                child: GitWorktreeSheetBody(
                  controller: c,
                  strings: c.strings,
                  onOpen: (_) {},
                ),
              ),
            ),
          );
          await c.refresh();
          await t.pumpAndSettle();
          expect(t.takeException(), isNull);
          if (scale == 1.0) {
            await expectLater(
              find.byType(MaterialApp),
              matchesGoldenFile('goldens/worktree_${tag}_${useW}.png'),
            );
            await expectLater(t, meetsGuideline(iOSTapTargetGuideline));
          }
          h.dispose();
        });
      }
  }

  testWidgets('blame wraps a long line and keeps its number at the start', (
    t,
  ) async {
    fixedSize(t, 390);
    final c = GitBlameController(
      service: FakeBlame()..long = true,
      workspacePath: '/r',
      strings: GitStrings.en,
    );
    await t.pumpWidget(
      host(GitBlameView(controller: c, strings: c.strings, onOpenCommit: (_) {})),
    );
    await c.load('lib/a.dart');
    await t.pumpAndSettle();
    expect(t.takeException(), isNull);
    // Pins the decision: the wrapped block centres, the number stays at the
    // row's start so the gutter remains a column of numbers on line starts.
    await expectLater(
      find.byType(MaterialApp),
      matchesGoldenFile('goldens/blame_wrap_ltr_390.png'),
    );
  });
}

List<GitBlameLine> _sampleLines() => [
  for (var i = 1; i <= 5; i++)
    GitBlameLine(
      line: i,
      hash: i <= 3 ? 'a1b2c3d4' : '0000000000000000',
      author: 'x',
      text: 't',
    ),
];

void fixedSize(WidgetTester t, int w) {
  t.view.physicalSize = Size(w * 1.0, w == 390 ? 844 : (w == 412 ? 915 : 932));
  t.view.devicePixelRatio = 1;
  addTearDown(t.view.reset);
}
