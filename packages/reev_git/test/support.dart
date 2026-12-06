import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_git/reev_git.dart';

const ws = '/repo';
const summary = GitRepositorySummary(
  workspacePath: ws,
  repoRoot: ws,
  branchName: 'feature/git-ui',
  trackingBranchName: 'origin/feature/git-ui',
  ahead: 2,
  behind: 0,
  isDirty: true,
);

GitFileChange fc(
  String p,
  GitChangeKind k,
  GitChangeSectionId s,
  int a,
  int r,
) => GitFileChange(
  path: '$ws/$p',
  repoRelativePath: p,
  workspaceRelativePath: p,
  kind: k,
  section: s,
  added: a,
  removed: r,
  isStaged: s == GitChangeSectionId.staged,
);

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
    fc(
      'lib/main.dart',
      GitChangeKind.modified,
      GitChangeSectionId.unstaged,
      2,
      1,
    ),
    fc(
      'lib/new_file.dart',
      GitChangeKind.added,
      GitChangeSectionId.unstaged,
      40,
      0,
    ),
    fc(
      'docs/تقرير.pdf',
      GitChangeKind.added,
      GitChangeSectionId.unstaged,
      1,
      0,
    ),
  ];
  final staged = [
    fc('README.md', GitChangeKind.modified, GitChangeSectionId.staged, 3, 3),
  ];
  @override
  Future<GitRefreshResult> refresh(
    String w, {
    bool includeIdentity = false,
    bool includeBranchComparison = false,
  }) async => GitRefreshResult(
    summary: summary,
    identity: const GitIdentity(userName: 'Ahmed', userEmail: 'a@e.co'),
    unstagedChanges: unstaged,
    stagedChanges: staged,
  );
  @override
  Future<List<GitFileChange>> getChanges(String w, GitChangeSourceId s) async =>
      s == GitChangeSourceId.staged ? staged : unstaged;
  @override
  Future<GitDiffResult> getDiff(
    String w,
    String p,
    GitChangeSourceId s,
  ) async => GitDiffResult(
    path: p,
    availability: GitDiffAvailability.patch,
    patch: patch,
  );
  @override
  Future<GitIdentity> getIdentity(String w) async =>
      const GitIdentity(userName: 'Ahmed', userEmail: 'a@e.co');
  @override
  Future<GitLocalBranchListResult> getLocalBranches(String w) async =>
      const GitLocalBranchListResult(
        headRefType: GitHeadRefType.branch,
        currentBranchName: 'feature/git-ui',
        branches: [
          GitLocalBranch(name: 'main'),
          GitLocalBranch(name: 'feature/git-ui', isCurrent: true),
          GitLocalBranch(name: 'fix/rtl-نص'),
        ],
      );
  @override
  Future<GitBranchMutationResult> switchBranch(String w, String t) async {
    calls.add('switch:$t');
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
    calls.add('create:$n');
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
  Future<void> stagePaths(String w, List<String> p) async =>
      calls.add('stage:${p.length}');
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
  }) async => const GitGeneratedCommitMessage(message: 'feat: port git UI');
  @override
  Future<GitPushResult> push(String w) async {
    calls.add('push');
    if (pushError != null) throw Exception(pushError);
    return const GitPushResult(branchName: 'feature/git-ui');
  }

  @override
  Future<GitCommitGraphResult> getCommitGraph(
    String w, {
    int maxCount = 50,
    int skip = 0,
  }) async => GitCommitGraphResult(commits: graphCommits(), hasMore: false);
}

List<GitCommitGraphCommit> graphCommits() => const [
  GitCommitGraphCommit(
    hash: 'a1',
    parents: ['b2', 'c3'],
    subject: 'Merge branch fix',
    authorName: 'Ahmed',
    authoredAtMs: 1764586800000,
    refs: [GitCommitGraphRef('feature/git-ui', GitCommitGraphRefKind.head)],
  ),
  GitCommitGraphCommit(
    hash: 'c3',
    parents: ['d4'],
    subject: 'إصلاح تخطيط RTL',
    authorName: 'Sara',
    authoredAtMs: 1764500000000,
  ),
  GitCommitGraphCommit(
    hash: 'b2',
    parents: ['d4'],
    subject: 'Add commit dialog',
    authorName: 'Ahmed',
    authoredAtMs: 1764400000000,
    refs: [GitCommitGraphRef('origin/main', GitCommitGraphRefKind.remote)],
  ),
  GitCommitGraphCommit(
    hash: 'd4',
    parents: [],
    subject: 'Initial commit',
    authorName: 'Ahmed',
    authoredAtMs: 1764300000000,
    refs: [GitCommitGraphRef('v1.0', GitCommitGraphRefKind.tag)],
  ),
];

/// Goldens are cut in UTC. [GitStrings.commitTime] formats the local fields of
/// an instant, so a machine in another zone renders a different time for the
/// same fixture and the master fails there. Pin the clock for every test host.
DateTime _utcClock(int ms) => DateTime.fromMillisecondsSinceEpoch(ms, isUtc: true);

/// The same tables pinned to the UTC clock, for widgets that take their strings
/// as a parameter instead of resolving them from the tree.
const stringsEn = GitStrings('en', toLocal: _utcClock);
const stringsAr = GitStrings('ar', toLocal: _utcClock);

Widget host(
  Widget child, {
  bool dark = false,
  bool rtl = false,
  double scale = 1,
}) => MaterialApp(
  debugShowCheckedModeBanner: false,
  theme: dark ? ReevTheme.zaiDark() : ReevTheme.zaiLight(),
  locale: Locale(rtl ? 'ar' : 'en'),
  supportedLocales: const [Locale('en'), Locale('ar')],
  localizationsDelegates: GlobalMaterialLocalizations.delegates,
  // The scope goes in builder, not around home: a dialog is built in the
  // Navigator's overlay, which is above home, so a scope placed inside home
  // leaves every dialog rendering the device zone again.
  builder: (c, w) => GitStringsScope(
    strings: GitStrings(rtl ? 'ar' : 'en', toLocal: _utcClock),
    child: MediaQuery(
      data: MediaQuery.of(c).copyWith(textScaler: TextScaler.linear(scale)),
      child: w!,
    ),
  ),
  home: Scaffold(body: child),
);

const _gw = int.fromEnvironment('GOLDEN_W', defaultValue: 390);
const _gh = int.fromEnvironment('GOLDEN_H', defaultValue: 844);

/// Default viewport. `--dart-define=GOLDEN_W=412 --dart-define=GOLDEN_H=915`
/// reruns every default-size test at that viewport; goldens get a `_<w>`
/// suffix for widths other than 390 (see flutter_test_config.dart).
void useSize(WidgetTester t, [Size s = const Size(390, 844)]) {
  if (s == const Size(390, 844)) s = Size(_gw * 1.0, _gh * 1.0);
  t.view.physicalSize = s;
  t.view.devicePixelRatio = 1;
  addTearDown(t.view.reset);
}

const longBranch =
    'feature/very-long-branch-name-for-wrapping-check-with-many-segments-and-ticket-12345';
const longSummary = GitRepositorySummary(
  workspacePath: ws,
  repoRoot: ws,
  branchName: longBranch,
  trackingBranchName: 'origin/$longBranch',
  ahead: 2,
  isDirty: true,
);

/// Standing rule: phone viewports 6.4-7in only.
const phoneSizes = [Size(390, 844), Size(412, 915), Size(430, 932)];

class FakeConflicts implements GitConflictService {
  final calls = <String>[];
  final choices = <int, GitConflictChoice>{};
  @override
  Future<List<GitConflictFile>> listConflicts(String w) async => [
    GitConflictFile(
      path: 'lib/main.dart',
      hunkCount: 2,
      resolvedCount: choices.length,
    ),
    const GitConflictFile(path: 'docs/ملف.md', hunkCount: 1, resolvedCount: 1),
    const GitConflictFile(path: 'assets/logo.png', hunkCount: 0),
  ];
  @override
  Future<List<GitConflictHunk>> getConflictHunks(String w, String p) async =>
      const [
        GitConflictHunk(
          index: 0,
          oursText: 'final a = 1;',
          theirsText: 'final a = 2;\nfinal b = 3;',
          oursLabel: 'HEAD',
          theirsLabel: 'feature/git-ui',
        ),
        GitConflictHunk(
          index: 1,
          oursText: 'print(old);',
          theirsText: 'print(new);',
          oursLabel: 'HEAD',
          theirsLabel: 'feature/git-ui',
        ),
      ];
  @override
  Future<void> resolveHunk(
    String w,
    String p,
    int i,
    GitConflictChoice c, {
    String? manualText,
  }) async {
    calls.add('resolve:$i:${c.name}');
    choices[i] = c;
  }

  @override
  Future<void> markResolved(String w, String p) async => calls.add('mark:$p');
}
