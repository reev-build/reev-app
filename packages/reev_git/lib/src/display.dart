/// Pure logic ported from git-action-menu/display.ts,
/// git-branch-switcher/display.ts, switchAssist.ts,
/// currentSessionFileScope.ts and GitPane/helpers.ts.
library;

import 'models.dart';

enum GitActionPrimary { commit, push }

bool canUseGitActionMenu(GitRepositorySummary s) =>
    s.isGitAvailable && s.isRepository;

GitActionPrimary? resolveGitActionMenuPrimaryAction({
  required bool actionAvailable,
  required bool commitEnabled,
  required bool pushEnabled,
}) {
  if (actionAvailable && commitEnabled) return GitActionPrimary.commit;
  if (actionAvailable && pushEnabled) return GitActionPrimary.push;
  return null;
}

bool canPushGitBranch(GitRepositorySummary s) {
  final name = s.branchName?.trim() ?? '';
  if (s.headRefType != GitHeadRefType.branch || name.isEmpty) return false;
  final tracking = s.trackingBranchName;
  return tracking == null || tracking.isEmpty || s.ahead > 0;
}

String resolveGitBranchTriggerLabel({
  required GitHeadRefType headRefType,
  required String? currentBranchName,
  required String detachedLabel,
  required String fallbackLabel,
}) {
  if (headRefType == GitHeadRefType.detached) return detachedLabel;
  final n = currentBranchName?.trim() ?? '';
  return n.isNotEmpty ? n : fallbackLabel;
}

bool matchesGitBranchSearch(String branchName, String searchText) {
  final q = searchText.trim().toLowerCase();
  if (q.isEmpty) return true;
  return branchName.trim().toLowerCase().contains(q);
}

GitBranchMutationIssue? primaryGitBranchIssue(
  List<GitBranchMutationIssue> issues,
) => issues.isEmpty ? null : issues.first;

bool isGitBranchCommitAssistIssue(GitBranchMutationIssueCode? code) =>
    code == GitBranchMutationIssueCode.trackedChangesWouldBeOverwritten ||
    code == GitBranchMutationIssueCode.untrackedChangesWouldBeOverwritten;

/// Message id (same ids as the original locale files) for a mutation issue,
/// or null when the raw `detail` / `message` should be shown instead.
String? resolveGitBranchIssueMessageId(GitBranchMutationIssue? issue) =>
    switch (issue?.code) {
      GitBranchMutationIssueCode.invalidBranchName =>
        'git.branchSwitcher.error.invalidBranchName',
      GitBranchMutationIssueCode.branchAlreadyExists =>
        'git.branchSwitcher.error.branchAlreadyExists',
      GitBranchMutationIssueCode.targetBranchNotFound =>
        'git.branchSwitcher.error.targetBranchNotFound',
      GitBranchMutationIssueCode.trackedChangesWouldBeOverwritten =>
        'git.branchSwitcher.error.trackedOverwrite',
      GitBranchMutationIssueCode.untrackedChangesWouldBeOverwritten =>
        'git.branchSwitcher.error.untrackedOverwrite',
      GitBranchMutationIssueCode.conflictsPresent =>
        'git.branchSwitcher.error.conflictsPresent',
      GitBranchMutationIssueCode.operationInProgress =>
        'git.branchSwitcher.error.operationInProgress',
      GitBranchMutationIssueCode.branchInOtherWorktree =>
        'git.branchSwitcher.error.branchInOtherWorktree',
      _ => null,
    };

String? resolveGitBranchSuccessMessageId(GitBranchMutationResult r) {
  if (!r.didChange) return null;
  if (r.action == GitBranchMutationAction.createAndSwitch || r.created) {
    return 'git.branchSwitcher.toast.createSuccess';
  }
  return 'git.branchSwitcher.toast.switchSuccess';
}

({List<String> visiblePaths, int remainingCount}) summarizeGitBranchIssuePaths(
  List<String>? paths, {
  int limit = 2,
}) {
  final n = (paths ?? const <String>[])
      .where((p) => p.trim().isNotEmpty)
      .toList();
  return (
    visiblePaths: n.take(limit).toList(),
    remainingCount: n.length > limit ? n.length - limit : 0,
  );
}

/// Locale-neutral "a, b" list. The original uses Intl.ListFormat (short
/// conjunction); [and] / [comma] come from the string table so Arabic gets
/// "،" and "و".
String formatGitBranchIssuePathList(
  List<String> paths, {
  String comma = ', ',
  String and = ' & ',
}) {
  if (paths.isEmpty) return '';
  if (paths.length == 1) return paths.first;
  if (paths.length == 2) return '${paths[0]}$and${paths[1]}';
  return '${paths.sublist(0, paths.length - 1).join(comma)}$comma'
      '${and.trimLeft()}${paths.last}';
}

List<GitCommitPreviewFile> buildGitBranchCommitPreviewFiles(
  List<GitFileChange> changes,
) {
  final byRepo = <String, GitCommitPreviewFile>{};
  for (final c in changes) {
    final existing = byRepo[c.repoRelativePath];
    if (existing == null) {
      byRepo[c.repoRelativePath] = GitCommitPreviewFile(
        stagePath: c.path,
        repoRelativePath: c.repoRelativePath,
        workspaceRelativePath: c.workspaceRelativePath,
        kind: c.kind,
        added: c.added,
        removed: c.removed,
      );
    } else {
      byRepo[c.repoRelativePath] = existing.copyWith(
        added: existing.added + c.added,
        removed: existing.removed + c.removed,
        kind: existing.kind == c.kind ? existing.kind : GitChangeKind.modified,
      );
    }
  }
  final out = byRepo.values.toList()
    ..sort((a, b) => a.repoRelativePath.compareTo(b.repoRelativePath));
  return out;
}

({int fileCount, int totalAdded, int totalRemoved}) getGitBranchCommitTotals(
  List<GitCommitPreviewFile> files,
) {
  var a = 0, r = 0;
  for (final f in files) {
    a += f.added;
    r += f.removed;
  }
  return (fileCount: files.length, totalAdded: a, totalRemoved: r);
}

List<GitCommitPreviewFile> selectGitBranchAffectedFiles({
  required List<GitCommitPreviewFile> files,
  required List<String>? issuePaths,
}) {
  final byRepo = {for (final f in files) f.repoRelativePath: f};
  return (issuePaths ?? const <String>[])
      .where((p) => p.trim().isNotEmpty)
      .map(
        (p) =>
            byRepo[p] ??
            GitCommitPreviewFile(
              stagePath: p,
              repoRelativePath: p,
              workspaceRelativePath: p,
              kind: GitChangeKind.modified,
              added: 0,
              removed: 0,
            ),
      )
      .toList();
}

String buildGitBranchAutoCommitMessage(String targetBranchName) {
  final n = targetBranchName.trim();
  return n.isNotEmpty
      ? 'chore: checkpoint before switching to $n'
      : 'chore: checkpoint before switching branches';
}

bool hasGitCommitIdentity(GitIdentity? identity) =>
    identity == null ||
    ((identity.userName ?? '').isNotEmpty &&
        (identity.userEmail ?? '').isNotEmpty);

/// State of the "blocked branch switch" assist flow.
class GitBranchSwitchAssistState {
  const GitBranchSwitchAssistState({
    required this.targetBranchName,
    required this.currentBranchName,
    required this.issue,
    required this.affectedFiles,
    required this.commitFiles,
    required this.stagePaths,
    required this.fileCount,
    required this.totalAdded,
    required this.totalRemoved,
    required this.identity,
  });
  final String targetBranchName;
  final String? currentBranchName;
  final GitBranchMutationIssue issue;
  final List<GitCommitPreviewFile> affectedFiles;
  final List<GitCommitPreviewFile> commitFiles;
  final List<String> stagePaths;
  final int fileCount;
  final int totalAdded;
  final int totalRemoved;
  final GitIdentity? identity;
}

enum GitBranchSwitchAssistStep { blocked, commit }

// ---- current-session file scope (git-action-menu/currentSessionFileScope.ts)

String _normScope(String p) => p
    .trim()
    .replaceAll('\\', '/')
    .replaceFirst(RegExp(r'^\.?/'), '')
    .replaceFirst(RegExp(r'/+$'), '');

String _normBase(String p) =>
    p.trim().replaceAll('\\', '/').replaceFirst(RegExp(r'/+$'), '');

String? _stripBase(String path, String base) {
  final p = _normBase(path), b = _normBase(base);
  if (p.isEmpty || b.isEmpty) return null;
  if (p == b) return '';
  final prefix = '$b/';
  if (p.startsWith(prefix)) return p.substring(prefix.length);
  if (p.toLowerCase().startsWith(prefix.toLowerCase())) {
    return p.substring(prefix.length);
  }
  return null;
}

List<String>? getCurrentSessionFilePaths(TaskChangeSummary? s) {
  final paths = <String>{
    for (final p in s?.filePaths ?? const <String>[])
      if (p.trim().isNotEmpty) p.trim(),
  }.toList();
  return paths.isEmpty ? null : paths;
}

Set<String>? _buildScope(
  TaskChangeSummary? summary,
  GitRepositorySummary git,
  String workspacePath,
) {
  final files = getCurrentSessionFilePaths(summary);
  if (files == null) return null;
  final scope = <String>{};
  void add(String? p) {
    if (p == null) return;
    final n = _normScope(p);
    if (n.isNotEmpty) scope.add(n);
  }

  var inRepo = _normScope(git.workspaceInRepoPath);
  if (inRepo.isEmpty) inRepo = '.';
  for (final f in files) {
    add(f);
    add(_stripBase(f, git.repoRoot));
    add(_stripBase(f, workspacePath));
    final n = _normScope(f);
    if (inRepo != '.' && !n.startsWith('$inRepo/')) add('$inRepo/$n');
  }
  return scope.isEmpty ? null : scope;
}

List<GitCommitPreviewFile> filterCommitPreviewFilesByCurrentSession({
  required List<GitCommitPreviewFile> files,
  required TaskChangeSummary? summary,
  required GitRepositorySummary gitSummary,
  required String workspacePath,
}) {
  final scope = _buildScope(summary, gitSummary, workspacePath);
  if (scope == null) return files;
  return files
      .where(
        (f) => [
          f.stagePath,
          f.repoRelativePath,
          f.workspaceRelativePath,
        ].any((p) => scope.contains(_normScope(p))),
      )
      .toList();
}

// ---- GitPane helpers

String gitSourceMessageId(GitChangeSourceId id) => switch (id) {
  GitChangeSourceId.unstaged => 'git.source.unstaged',
  GitChangeSourceId.staged => 'git.source.staged',
  GitChangeSourceId.branch => 'git.source.branch',
  GitChangeSourceId.lastTurn => 'git.source.lastTurn',
};

String gitDiffFallbackMessageId(GitDiffAvailability a) => switch (a) {
  GitDiffAvailability.binary => 'git.diff.binaryTitle',
  GitDiffAvailability.truncated => 'git.diff.truncatedTitle',
  _ => 'git.diff.unavailableTitle',
};

String gitDiffCacheKey(GitChangeSourceId s, String path) => '${s.name}:$path';

String gitSectionMessageId(GitChangeSectionId s) => switch (s) {
  GitChangeSectionId.staged => 'git.section.staged',
  GitChangeSectionId.unstaged => 'git.section.unstaged',
  GitChangeSectionId.untracked => 'git.section.untracked',
  GitChangeSectionId.conflicted => 'git.section.conflicted',
  GitChangeSectionId.branch => 'git.section.branch',
  GitChangeSectionId.lastTurn => 'git.section.lastTurn',
};

/// Source option row (id, count, readonly) — `GitPaneSourceOption`.
class GitPaneSourceOption {
  const GitPaneSourceOption(
    this.id, {
    this.count = 0,
    this.readonly = false,
    this.disabled = false,
  });
  final GitChangeSourceId id;
  final int count;
  final bool readonly;
  final bool disabled;
}

/// A file change plus an optional pre-loaded diff (last-turn snapshots).
class GitPaneFileChange {
  const GitPaneFileChange(this.change, {this.diff});
  final GitFileChange change;
  final GitDiffResult? diff;
  String get path => change.path;
}

class GitPaneSection {
  const GitPaneSection(this.id, this.changes);
  final GitChangeSectionId id;
  final List<GitPaneFileChange> changes;
}

class GitPaneDataset {
  const GitPaneDataset(
    this.id, {
    this.sections = const [],
    this.readonly = false,
    this.comparisonLabel,
  });
  final GitChangeSourceId id;
  final List<GitPaneSection> sections;
  final bool readonly;
  final String? comparisonLabel;
  List<GitPaneFileChange> get changes => [
    for (final s in sections) ...s.changes,
  ];
}

/// Section order per source (useGitRepository.ts SECTION_ORDER_BY_SOURCE).
const gitSectionOrderBySource = <GitChangeSourceId, List<GitChangeSectionId>>{
  GitChangeSourceId.unstaged: [
    GitChangeSectionId.unstaged,
    GitChangeSectionId.untracked,
    GitChangeSectionId.conflicted,
  ],
  GitChangeSourceId.staged: [GitChangeSectionId.staged],
  GitChangeSourceId.branch: [GitChangeSectionId.branch],
};

GitPaneDataset buildGitPaneDataset(
  GitChangeSourceId id,
  List<GitFileChange> changes, {
  String? comparisonLabel,
}) {
  final order = gitSectionOrderBySource[id] ?? const [];
  final sections = <GitPaneSection>[
    for (final sec in order)
      if (changes.any((c) => c.section == sec))
        GitPaneSection(sec, [
          for (final c in changes)
            if (c.section == sec) GitPaneFileChange(c),
        ]),
  ];
  return GitPaneDataset(
    id,
    sections: sections,
    readonly: id == GitChangeSourceId.branch,
    comparisonLabel: comparisonLabel,
  );
}

/// Header capsule stats (sum of +/- of the unstaged+staged datasets).
({int added, int removed}) gitChangeTotals(Iterable<GitFileChange> changes) {
  var a = 0, r = 0;
  for (final c in changes) {
    a += c.added;
    r += c.removed;
  }
  return (added: a, removed: r);
}

/// Diff preview plan: the original picks between a rich renderer, a patch
/// renderer and a plain-text fallback by size. The Flutter diff view always
/// renders from the patch, so the only thing that matters is the line cap.
const gitDiffMaxRenderedLines = 4000;

List<String> splitPatchLines(String patch) => patch.split(RegExp(r'\r?\n'));
