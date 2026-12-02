import 'package:flutter/widgets.dart' show TextDirection;
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_git/reev_git.dart';
import 'package:reev_git/src/strings_data.dart';
import 'support.dart';

void main() {
  group('graph layout', () {
    test('merge produces two lanes and a curve', () {
      final l = layoutGitGraph(graphCommits());
      expect(l.rows.length, 4);
      expect(l.laneCount, greaterThanOrEqualTo(2));
      expect(l.paths.any((p) => p.isCurve), isTrue);
      expect(l.rows.first.laneIndex, 0);
    });
    test('empty input', () => expect(layoutGitGraph(const []).rows, isEmpty));
    test('linear history stays on lane 0', () {
      final l = layoutGitGraph(const [
        GitCommitGraphCommit(hash: 'a', parents: ['b']),
        GitCommitGraphCommit(hash: 'b', parents: []),
      ]);
      expect(l.rows.every((r) => r.laneIndex == 0), isTrue);
    });
  });

  group('strings', () {
    test('western digits in arabic (product ruling)', () {
      expect(GitStrings.ar.number(120), '120');
      expect(
        GitStrings.ar.commitTime(1764586800000),
        matches(RegExp('^\u2066[0-9/: ]+\u2069\$')),
      );
    });
    test('first strong direction', () {
      expect(
        gitFirstStrongDirection('Fix bug', fallback: TextDirection.rtl),
        TextDirection.ltr,
      );
      expect(
        gitFirstStrongDirection('تقرير.pdf', fallback: TextDirection.ltr),
        TextDirection.rtl,
      );
      expect(
        gitFirstStrongDirection('123 ', fallback: TextDirection.rtl),
        TextDirection.rtl,
      );
    });
    test('arabic plurals', () {
      expect(GitStrings.ar.files(1), isNot(contains('١')));
      expect(GitStrings.ar.files(2), isNot(GitStrings.ar.files(3)));
      expect(GitStrings.ar.files(3), isNot(GitStrings.ar.files(11)));
    });
    test('arabic zero category matches ARB', () {
      expect(GitStrings.ar.files(0), 'لا ملفات');
      expect(GitStrings.ar.omittedLines(0), contains('0'));
    });
    test('english plural', () {
      expect(GitStrings.en.files(1), contains('1'));
      expect(GitStrings.en.files(5), contains('5'));
    });
    test('every en key has ar', () {
      expect(gitStringsAr.keys.toSet(), gitStringsEn.keys.toSet());
    });
    test('omitted lines labels', () {
      expect(GitStrings.en.omittedLines(5), '5 lines omitted');
      expect(GitStrings.ar.omittedLines(2), 'تم حذف سطرين من العرض');
    });
  });

  group('display helpers', () {
    test('push only when ahead or untracked', () {
      expect(canPushGitBranch(summary), isTrue);
      expect(
        canPushGitBranch(
          const GitRepositorySummary(
            workspacePath: ws,
            branchName: 'm',
            trackingBranchName: 'o/m',
          ),
        ),
        isFalse,
      );
      expect(
        canPushGitBranch(
          const GitRepositorySummary(workspacePath: ws, branchName: 'm'),
        ),
        isTrue,
      );
      expect(
        canPushGitBranch(
          const GitRepositorySummary(
            workspacePath: ws,
            headRefType: GitHeadRefType.detached,
          ),
        ),
        isFalse,
      );
    });
    test('branch search', () {
      expect(matchesGitBranchSearch('Feature/X', 'feat'), isTrue);
      expect(matchesGitBranchSearch('main', 'zz'), isFalse);
    });
    test('path list', () {
      expect(formatGitBranchIssuePathList(['a', 'b', 'c']), 'a, b, & c');
    });
  });

  group('controllers', () {
    test('repository refresh and totals', () async {
      final c = GitRepositoryController(service: FakeGit(), workspacePath: ws);
      await c.refresh();
      expect(c.dirtyFileCount, 4);
      expect(c.currentDataset.sections, isNotEmpty);
    });
    test('commit then push flow', () async {
      final g = FakeGit();
      final toasts = <String>[];
      final c = GitActionController(
        service: g,
        workspacePath: ws,
        strings: GitStrings.en,
        onRefreshGit: () {},
        toast: toasts.add,
      );
      c.updateSummary(summary);
      await c.openCommitDialog();
      expect(c.commitState, isNotNull);
      c.setCommitMessage('feat: x');
      await c.commitAction(pushAfterCommit: true);
      expect(
        g.calls,
        containsAllInOrder(['stage:4', 'commit:feat: x', 'push']),
      );
    });
    test('push failure keeps dialog with error', () async {
      final g = FakeGit()..pushError = 'remote rejected';
      final c = GitActionController(
        service: g,
        workspacePath: ws,
        strings: GitStrings.en,
        onRefreshGit: () {},
        toast: (_) {},
      );
      c.updateSummary(summary);
      c.openPushDialog();
      await c.submitPush();
      expect(c.pushDialogOpen, isTrue);
      expect(c.pushError, contains('remote rejected'));
    });
    test('generate bumps tick and sets message', () async {
      final c = GitActionController(
        service: FakeGit(),
        workspacePath: ws,
        strings: GitStrings.en,
        onRefreshGit: () {},
        toast: (_) {},
      );
      c.updateSummary(summary);
      await c.openCommitDialog();
      final t = c.messageGeneratedTick;
      await c.generateMessage();
      expect(c.commitMessage, 'feat: port git UI');
      expect(c.messageGeneratedTick, t + 1);
    });
    test('branch switch and create', () async {
      final g = FakeGit();
      final c = GitBranchSwitcherController(
        service: g,
        workspacePath: ws,
        strings: GitStrings.en,
        onRefreshGit: () {},
        toast: (_) {},
      );
      await c.switchBranch('main');
      await c.createBranchAndSwitch();
      expect(g.calls.first, 'switch:main');
    });
    test('graph controller loads', () async {
      final c = GitGraphController(
        service: FakeGit(),
        workspacePath: ws,
        strings: GitStrings.en,
        toast: (_) {},
      );
      await c.loadInitial();
      expect(c.commits.length, 4);
      c.select('a1');
      expect(c.selectedHash, 'a1');
    });
  });
}
