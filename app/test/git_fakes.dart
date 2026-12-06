/// App-side git service fake.
///
/// It implements [GitService] directly rather than extending [RpcGitService]:
/// a subclass would drag the `host/git/*` transport into every test and let a
/// missing method pass silently through the real adapter. Anything a widget
/// under test has no business calling throws, so an accidental call names
/// itself instead of returning fake data.
library;

import 'package:reev_git/reev_git.dart';

const fakeGitWorkspace = '/w';

const fakeGitPatch = '''diff --git a/lib/main.dart b/lib/main.dart
index 111..222 100644
--- a/lib/main.dart
+++ b/lib/main.dart
@@ -1,3 +1,4 @@
 void main() {
-  print('a');
+  print('b');
+  print('c');
 }
''';

GitFileChange fakeGitChange(
  String path, {
  GitChangeKind kind = GitChangeKind.modified,
  GitChangeSectionId section = GitChangeSectionId.unstaged,
  int added = 2,
  int removed = 1,
}) => GitFileChange(
  path: '$fakeGitWorkspace/$path',
  repoRelativePath: path,
  workspaceRelativePath: path,
  kind: kind,
  section: section,
  added: added,
  removed: removed,
  isStaged: section == GitChangeSectionId.staged,
);

class FakeGitService implements GitService {
  FakeGitService({
    List<GitFileChange>? unstaged,
    List<GitFileChange>? staged,
    this.summary = const GitRepositorySummary(
      workspacePath: fakeGitWorkspace,
      repoRoot: fakeGitWorkspace,
      branchName: 'main',
      trackingBranchName: 'origin/main',
      isDirty: true,
    ),
  }) : unstaged = unstaged ?? [fakeGitChange('lib/main.dart')],
       staged = staged ?? const [];

  final GitRepositorySummary summary;
  final List<GitFileChange> unstaged;
  final List<GitFileChange> staged;

  /// Every method name this fake was asked for, in order.
  final calls = <String>[];

  @override
  Future<GitRefreshResult> refresh(
    String w, {
    bool includeIdentity = false,
    bool includeBranchComparison = false,
  }) async {
    calls.add('refresh');
    return GitRefreshResult(
      summary: summary,
      identity: const GitIdentity(userName: 'Ahmed', userEmail: 'a@e.co'),
      unstagedChanges: unstaged,
      stagedChanges: staged,
    );
  }

  @override
  Future<List<GitFileChange>> getChanges(
    String w,
    GitChangeSourceId s,
  ) async {
    calls.add('getChanges:${s.name}');
    return s == GitChangeSourceId.staged ? staged : unstaged;
  }

  @override
  Future<GitDiffResult> getDiff(
    String w,
    String p,
    GitChangeSourceId s,
  ) async {
    calls.add('getDiff:${s.name}:$p');
    return GitDiffResult(
      path: p,
      availability: GitDiffAvailability.patch,
      patch: fakeGitPatch,
    );
  }

  @override
  Future<GitIdentity> getIdentity(String w) async {
    calls.add('getIdentity');
    return const GitIdentity(userName: 'Ahmed', userEmail: 'a@e.co');
  }

  @override
  Future<GitLocalBranchListResult> getLocalBranches(String w) async {
    calls.add('getLocalBranches');
    return const GitLocalBranchListResult(
      headRefType: GitHeadRefType.branch,
      currentBranchName: 'main',
      branches: [GitLocalBranch(name: 'main', isCurrent: true)],
    );
  }

  @override
  Future<GitBranchMutationResult> switchBranch(String w, String t) async {
    calls.add('switchBranch:$t');
    return GitBranchMutationResult(
      ok: true,
      action: GitBranchMutationAction.switchBranch,
      summary: summary,
      branchName: t,
      didChange: true,
    );
  }

  @override
  Future<GitBranchMutationResult> createBranchAndSwitch(
    String w,
    String n,
  ) async {
    calls.add('createBranchAndSwitch:$n');
    return GitBranchMutationResult(
      ok: true,
      action: GitBranchMutationAction.createAndSwitch,
      summary: summary,
      branchName: n,
      didChange: true,
      created: true,
    );
  }

  @override
  Future<void> stagePaths(String w, List<String> p) async {
    calls.add('stagePaths:${p.length}');
  }

  @override
  Future<GitCommitResult> commit(
    String w, {
    required String message,
    List<String>? paths,
    bool stagedOnly = false,
  }) async {
    calls.add('commit:$message');
    return GitCommitResult(commitHash: 'abc1234', summary: summary);
  }

  @override
  Future<GitGeneratedCommitMessage> generateCommitMessage(
    String w, {
    String? workspaceIdentity,
    String? locale,
    bool includeUnstaged = true,
    List<String>? currentSessionFilePaths,
    GitCommitMessageConversationContext? conversationContext,
  }) async {
    calls.add('generateCommitMessage');
    return const GitGeneratedCommitMessage(message: 'feat: fake');
  }

  @override
  Future<GitPushResult> push(String w) async {
    calls.add('push');
    return const GitPushResult(branchName: 'main');
  }

  @override
  Future<GitCommitGraphResult> getCommitGraph(
    String w, {
    int maxCount = 50,
    int skip = 0,
  }) async {
    calls.add('getCommitGraph');
    return const GitCommitGraphResult(commits: [], hasMore: false);
  }
}
