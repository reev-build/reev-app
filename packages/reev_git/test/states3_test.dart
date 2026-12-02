import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_git/reev_git.dart';
import 'support.dart';

const _longAr =
    'لا يوجد اتصال بالإنترنت الآن، تعذر الوصول إلى المستودع البعيد. تحقق من الشبكة ثم أعد المحاولة.';

class _NoRepo extends FakeGit {
  _NoRepo({this.git = true});
  final bool git;
  @override
  Future<GitRefreshResult> refresh(
    String w, {
    bool includeIdentity = false,
    bool includeBranchComparison = false,
  }) async => GitRefreshResult(
    summary: GitRepositorySummary(
      workspacePath: w,
      isGitAvailable: git,
      isRepository: false,
    ),
  );
}

class _Clean extends FakeGit {
  @override
  Future<GitRefreshResult> refresh(
    String w, {
    bool includeIdentity = false,
    bool includeBranchComparison = false,
  }) async => const GitRefreshResult(summary: summary);
}

class _Offline extends FakeGit {
  @override
  Future<GitCommitResult> commit(
    String w, {
    required String message,
    List<String>? paths,
    bool stagedOnly = false,
  }) async => throw Exception(_longAr);
  @override
  Future<GitPushResult> push(String w) async => throw Exception(_longAr);
}

void main() {
  for (final rtl in [false, true]) {
    final tag = rtl ? 'rtl' : 'ltr';
    Widget wrap(Widget w, {double scale = 1}) => host(
      Directionality(
        textDirection: rtl ? TextDirection.rtl : TextDirection.ltr,
        child: w,
      ),
      rtl: rtl,
      scale: scale,
    );

    for (final scale in [1.0, 2.0]) {
      for (final kind in ['norepo', 'nogit', 'clean']) {
        testWidgets('pane $kind $tag x$scale', (t) async {
          useSize(t);
          final c = GitRepositoryController(
            service: kind == 'clean'
                ? _Clean()
                : _NoRepo(git: kind == 'norepo'),
            workspacePath: ws,
          );
          await t.pumpWidget(wrap(GitPane(controller: c), scale: scale));
          await c.refresh();
          await t.pumpAndSettle();
          expect(t.takeException(), isNull);
          if (scale == 1) {
            await expectLater(
              find.byType(MaterialApp),
              matchesGoldenFile('goldens/state_pane_${kind}_$tag.png'),
            );
          }
        });
      }

      testWidgets('commit and push offline $tag x$scale', (t) async {
        useSize(t);
        final g = _Offline();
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
            scale: scale,
          ),
        );
        await ac.primaryPressed();
        await t.pumpAndSettle();
        ac.commitMessage = 'feat: x';
        await ac.commitAction();
        await t.pumpAndSettle();
        expect(ac.commitError, isNotNull);
        expect(t.takeException(), isNull);
        if (scale == 1) {
          await expectLater(
            find.byType(MaterialApp),
            matchesGoldenFile('goldens/state_commit_offline_$tag.png'),
          );
        }
        // Close the commit dialog, then push offline.
        Navigator.of(t.element(find.byType(GitCommitDialog))).pop();
        await t.pumpAndSettle();
        ac.openPushDialog();
        await t.pumpAndSettle();
        await ac.submitPush();
        await t.pumpAndSettle();
        expect(t.takeException(), isNull);
        if (scale == 1) {
          await expectLater(
            find.byType(MaterialApp),
            matchesGoldenFile('goldens/state_push_offline_$tag.png'),
          );
        }
      });
    }

    // Screen-reader order: simulated TalkBack/VoiceOver swipe traversal.
    List<String> spoken(WidgetTester t) {
      final out = <String>[];
      final it = t.semantics.simulatedAccessibilityTraversal();
      for (final n in it) {
        final l = n.label.trim();
        if (l.isNotEmpty) out.add(l);
      }
      return out;
    }

    void inOrder(List<String> got, List<Pattern> want) {
      var from = 0;
      for (final w in want) {
        final i = got.indexWhere((e) => e.contains(w), from);
        expect(i, isNonNegative, reason: 'missing/out of order: $w in $got');
        from = i + 1;
      }
    }

    testWidgets('screen reader order: worktree sheet $tag', (t) async {
      useSize(t);
      final h = t.ensureSemantics();
      final s = rtl ? GitStrings.ar : GitStrings.en;
      final c = GitWorktreeController(
        service: _Wt(),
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
      inOrder(spoken(t), [
        s.t('git.worktree.title'),
        '/work/repo,',
        '/work/repo-a',
        s.t('git.worktree.remove'),
        s.t('git.worktree.new'),
        s.t('git.worktree.add'),
      ]);
      h.dispose();
    });

    testWidgets('screen reader order: conflict file $tag', (t) async {
      useSize(t);
      final h = t.ensureSemantics();
      final s = rtl ? GitStrings.ar : GitStrings.en;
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
              return GitConflictFileView(controller: c);
            },
          ),
        ),
      );
      await c.refresh();
      await c.open(c.files.first.path);
      await t.pumpAndSettle();
      final got = spoken(t);
      expect(got.length, greaterThan(4), reason: '$got');
      // Hunk 1 appears before hunk 2; ours before theirs inside a hunk.
      inOrder(got, [
        RegExp('final a = 1;[\\s\\S]*final a = 2;'),
        'print(old);',
      ]);
      h.dispose();
    });

    testWidgets('screen reader order: graph $tag', (t) async {
      useSize(t);
      final h = t.ensureSemantics();
      final s = rtl ? GitStrings.ar : GitStrings.en;
      final gc = GitGraphController(
        service: FakeGit(),
        workspacePath: ws,
        strings: s,
        toast: (_) {},
      );
      await gc.loadInitial();
      await t.pumpWidget(wrap(GitGraphPane(controller: gc)));
      await t.pumpAndSettle();
      final got = spoken(t);
      inOrder(got, ['Merge branch fix']);
      // Commits are read newest first, as drawn.
      final order = graphCommits().map((e) => e.subject).toList();
      var last = -1;
      for (final subj in order) {
        final i = got.indexWhere((e) => e.contains(subj));
        if (i < 0) continue;
        expect(i, greaterThan(last), reason: '$subj out of order in $got');
        last = i;
      }
      h.dispose();
    });
  }
}

class _Wt implements GitWorktreeService {
  @override
  Future<List<GitWorktree>> listWorktrees(String w) async => const [
    GitWorktree(
      path: '/work/repo',
      head: 'aaaaaaa1',
      branch: 'main',
      isMain: true,
    ),
    GitWorktree(path: '/work/repo-a', head: 'bbbbbbb2', branch: 'a'),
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
