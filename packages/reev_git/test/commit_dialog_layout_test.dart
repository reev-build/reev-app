import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_git/reev_git.dart';
import 'support.dart';

void main() {
  for (final rtl in [false, true]) {
    final tag = rtl ? 'rtl' : 'ltr';

    testWidgets(
      'commit step: identity warning banner sits above the message field $tag',
      (t) async {
        useSize(t);
        final s = rtl ? GitStrings.ar : GitStrings.en;
        final c = GitBranchSwitcherController(
          service: FakeGit(),
          workspacePath: ws,
          strings: s,
          onRefreshGit: () {},
          toast: (_) {},
        );
        // Commit step with a missing identity: the reference
        // (GitBranchDialogs.tsx, space-y-5) puts the identity warning
        // banner between the panel and the message field.
        c.assistState = GitBranchSwitchAssistState(
          targetBranchName: 'main',
          currentBranchName: 'feature/git-ui',
          issue: const GitBranchMutationIssue(
            code: GitBranchMutationIssueCode.trackedChangesWouldBeOverwritten,
          ),
          affectedFiles: const [],
          commitFiles: const [
            GitCommitPreviewFile(
              stagePath: 'lib/main.dart',
              repoRelativePath: 'lib/main.dart',
              workspaceRelativePath: 'lib/main.dart',
              kind: GitChangeKind.modified,
              added: 2,
              removed: 1,
            ),
          ],
          stagePaths: const ['lib/main.dart'],
          fileCount: 1,
          totalAdded: 2,
          totalRemoved: 1,
          identity: const GitIdentity(userName: '', userEmail: ''),
        );
        c.assistStep = GitBranchSwitchAssistStep.commit;
        await t.pumpWidget(
          host(
            Directionality(
              textDirection: rtl ? TextDirection.rtl : TextDirection.ltr,
              child: GitBranchAssistDialog(controller: c),
            ),
            rtl: rtl,
          ),
        );
        await t.pumpAndSettle();

        final banner = find.text(
          s.t('git.branchSwitcher.commitDialog.identityMissing'),
        );
        final label = find.text(
          s.t('git.branchSwitcher.commitDialog.messageLabel'),
        );
        final helper = find.text(
          s.t('git.branchSwitcher.commitDialog.messageHelper'),
        );
        expect(banner, findsOneWidget);
        expect(label, findsOneWidget);
        expect(helper, findsOneWidget);
        // The banner is a GitNotice warning banner above the message field,
        // not helper text under it.
        expect(
          find.ancestor(of: banner, matching: find.byType(GitNotice)),
          findsOneWidget,
        );
        final bannerY = t.getTopLeft(banner).dy;
        final labelY = t.getTopLeft(label).dy;
        final helperY = t.getTopLeft(helper).dy;
        expect(bannerY, lessThan(labelY));
        expect(labelY, lessThan(helperY));
        expect(t.takeException(), isNull);
      },
    );
  }
}
