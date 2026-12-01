import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_git/reev_git.dart';

const ws = '/repo';
const summary = GitRepositorySummary(
  workspacePath: ws, repoRoot: ws, branchName: 'feature/git-ui',
  trackingBranchName: 'origin/feature/git-ui', ahead: 2, behind: 0, isDirty: true,
);

GitFileChange fc(String p, GitChangeKind k, GitChangeSectionId s, int a, int r) => GitFileChange(
    path: '$ws/$p', repoRelativePath: p, workspaceRelativePath: p, kind: k, section: s, added: a, removed: r,
    isStaged: s == GitChangeSectionId.staged);

const patch = '''diff --git a/lib/main.dart b/lib/main.dart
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

class FakeGit implements GitService {
  String? pushError;
  final calls = <String>[];
  final unstaged = [
    fc('lib/main.dart', GitChangeKind.modified, GitChangeSectionId.unstaged, 2, 1),
    fc('lib/new_file.dart', GitChangeKind.added, GitChangeSectionId.unstaged, 40, 0),
    fc('docs/تقرير.pdf', GitChangeKind.added, GitChangeSectionId.unstaged, 1, 0),
  ];
  final staged = [fc('README.md', GitChangeKind.modified, GitChangeSectionId.staged, 3, 3)];
  @override
  Future<GitRefreshResult> refresh(String w, {bool includeIdentity = false, bool includeBranchComparison = false}) async =>
      GitRefreshResult(summary: summary, identity: const GitIdentity(userName: 'Ahmed', userEmail: 'a@e.co'), unstagedChanges: unstaged, stagedChanges: staged);
  @override
  Future<List<GitFileChange>> getChanges(String w, GitChangeSourceId s) async => s == GitChangeSourceId.staged ? staged : unstaged;
  @override
  Future<GitDiffResult> getDiff(String w, String p, GitChangeSourceId s) async =>
      GitDiffResult(path: p, availability: GitDiffAvailability.patch, patch: patch);
  @override
  Future<GitIdentity> getIdentity(String w) async => const GitIdentity(userName: 'Ahmed', userEmail: 'a@e.co');
  @override
  Future<GitLocalBranchListResult> getLocalBranches(String w) async => const GitLocalBranchListResult(
      headRefType: GitHeadRefType.branch, currentBranchName: 'feature/git-ui', branches: [
        GitLocalBranch(name: 'main'), GitLocalBranch(name: 'feature/git-ui', isCurrent: true), GitLocalBranch(name: 'fix/rtl-نص')]);
  @override
  Future<GitBranchMutationResult> switchBranch(String w, String t) async {
    calls.add('switch:$t');
    return GitBranchMutationResult(ok: true, action: GitBranchMutationAction.switchBranch, summary: summary, branchName: t, didChange: true);
  }
  @override
  Future<GitBranchMutationResult> createBranchAndSwitch(String w, String n) async {
    calls.add('create:$n');
    return GitBranchMutationResult(ok: true, action: GitBranchMutationAction.createAndSwitch, summary: summary, branchName: n, didChange: true, created: true);
  }
  @override
  Future<void> stagePaths(String w, List<String> p) async => calls.add('stage:${p.length}');
  @override
  Future<GitCommitResult> commit(String w, {required String message, List<String>? paths, bool stagedOnly = false}) async {
    calls.add('commit:$message');
    return GitCommitResult(commitHash: 'abc1234', summary: summary);
  }
  @override
  Future<GitGeneratedCommitMessage> generateCommitMessage(String w, {String? workspaceIdentity, String? locale, bool includeUnstaged = true, List<String>? currentSessionFilePaths, GitCommitMessageConversationContext? conversationContext}) async =>
      const GitGeneratedCommitMessage(message: 'feat: port git UI');
  @override
  Future<GitPushResult> push(String w) async {
    calls.add('push');
    if (pushError != null) throw Exception(pushError);
    return const GitPushResult(branchName: 'feature/git-ui');
  }
  @override
  Future<GitCommitGraphResult> getCommitGraph(String w, {int maxCount = 50, int skip = 0}) async => GitCommitGraphResult(commits: graphCommits(), hasMore: false);
}

List<GitCommitGraphCommit> graphCommits() => const [
  GitCommitGraphCommit(hash: 'a1', parents: ['b2', 'c3'], subject: 'Merge branch fix', authorName: 'Ahmed', authoredAtMs: 1764586800000, refs: [GitCommitGraphRef('feature/git-ui', GitCommitGraphRefKind.head)]),
  GitCommitGraphCommit(hash: 'c3', parents: ['d4'], subject: 'إصلاح تخطيط RTL', authorName: 'Sara', authoredAtMs: 1764500000000),
  GitCommitGraphCommit(hash: 'b2', parents: ['d4'], subject: 'Add commit dialog', authorName: 'Ahmed', authoredAtMs: 1764400000000, refs: [GitCommitGraphRef('origin/main', GitCommitGraphRefKind.remote)]),
  GitCommitGraphCommit(hash: 'd4', parents: [], subject: 'Initial commit', authorName: 'Ahmed', authoredAtMs: 1764300000000, refs: [GitCommitGraphRef('v1.0', GitCommitGraphRefKind.tag)]),
];

Widget host(Widget child, {bool dark = false, bool rtl = false, double scale = 1}) => MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: dark ? ReevTheme.zaiDark() : ReevTheme.zaiLight(),
      locale: Locale(rtl ? 'ar' : 'en'),
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: GlobalMaterialLocalizations.delegates,
      builder: (c, w) => MediaQuery(data: MediaQuery.of(c).copyWith(textScaler: TextScaler.linear(scale)), child: w!),
      home: Scaffold(body: child),
    );

void useSize(WidgetTester t, [Size s = const Size(390, 844)]) {
  t.view.physicalSize = s;
  t.view.devicePixelRatio = 1;
  addTearDown(t.view.reset);
}

const longBranch = 'feature/very-long-branch-name-for-wrapping-check-with-many-segments-and-ticket-12345';
const longSummary = GitRepositorySummary(
  workspacePath: ws, repoRoot: ws, branchName: longBranch,
  trackingBranchName: 'origin/$longBranch', ahead: 2, isDirty: true,
);

/// Standing rule: phone viewports 6.4-7in only.
const phoneSizes = [Size(390, 844), Size(412, 915), Size(430, 932)];
