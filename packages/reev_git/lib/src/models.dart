/// Data model for the Git UI. 1:1 with `packages/shared/src/git.ts` of the
/// original app (only the parts the UI reads or sends).
library;

enum GitHeadRefType { branch, detached }

enum GitChangeKind { modified, added, deleted, renamed }

enum GitChangeSourceId { unstaged, staged, branch, lastTurn }

enum GitChangeSectionId {
  staged,
  unstaged,
  untracked,
  conflicted,
  branch,
  lastTurn,
}

enum GitDiffAvailability { patch, binary, truncated, unavailable }

enum GitBranchMutationAction { switchBranch, createAndSwitch }

enum GitBranchMutationIssueCode {
  invalidBranchName,
  branchAlreadyExists,
  targetBranchNotFound,
  trackedChangesWouldBeOverwritten,
  untrackedChangesWouldBeOverwritten,
  conflictsPresent,
  operationInProgress,
  branchInOtherWorktree,
  unknown,
}

enum GitCommitGraphRefKind { branch, remote, tag, head }

class GitRepositorySummary {
  const GitRepositorySummary({
    required this.workspacePath,
    this.repoRoot = '',
    this.workspaceInRepoPath = '.',
    this.branchName,
    this.trackingBranchName,
    this.headRefType = GitHeadRefType.branch,
    this.ahead = 0,
    this.behind = 0,
    this.isDirty = false,
    this.isGitAvailable = true,
    this.isRepository = true,
  });

  final String workspacePath;
  final String repoRoot;
  final String workspaceInRepoPath;
  final String? branchName;
  final String? trackingBranchName;
  final GitHeadRefType headRefType;
  final int ahead;
  final int behind;
  final bool isDirty;
  final bool isGitAvailable;
  final bool isRepository;
}

class GitFileChange {
  const GitFileChange({
    required this.path,
    required this.repoRelativePath,
    required this.workspaceRelativePath,
    required this.kind,
    required this.section,
    this.added = 0,
    this.removed = 0,
    this.isStaged = false,
    this.isUntracked = false,
    this.isConflicted = false,
  });

  final String path;
  final String repoRelativePath;
  final String workspaceRelativePath;
  final GitChangeKind kind;
  final GitChangeSectionId section;
  final int added;
  final int removed;
  final bool isStaged;
  final bool isUntracked;
  final bool isConflicted;
}

class GitDiffResult {
  const GitDiffResult({
    required this.path,
    required this.availability,
    this.patch,
    this.beforeContent,
    this.afterContent,
    this.summary,
  });

  final String path;
  final GitDiffAvailability availability;
  final String? patch;
  final String? beforeContent;
  final String? afterContent;
  final String? summary;
}

class GitIdentity {
  const GitIdentity({this.userName, this.userEmail});
  final String? userName;
  final String? userEmail;
}

class GitRefreshResult {
  const GitRefreshResult({
    required this.summary,
    this.identity,
    this.unstagedChanges = const [],
    this.stagedChanges = const [],
    this.branchComparison,
  });
  final GitRepositorySummary summary;
  final GitIdentity? identity;
  final List<GitFileChange> unstagedChanges;
  final List<GitFileChange> stagedChanges;
  final GitBranchComparison? branchComparison;
}

class GitBranchComparison {
  const GitBranchComparison({
    this.baseRef,
    this.headRef,
    this.comparisonLabel,
    this.changes = const [],
  });
  final String? baseRef;
  final String? headRef;
  final String? comparisonLabel;
  final List<GitFileChange> changes;
}

class GitLocalBranch {
  const GitLocalBranch({
    required this.name,
    this.isCurrent = false,
    this.upstreamName,
    this.commitHash,
    this.commitTimestampMs,
  });
  final String name;
  final bool isCurrent;
  final String? upstreamName;
  final String? commitHash;
  final int? commitTimestampMs;
}

class GitLocalBranchListResult {
  const GitLocalBranchListResult({
    required this.headRefType,
    required this.currentBranchName,
    required this.branches,
  });
  final GitHeadRefType headRefType;
  final String? currentBranchName;
  final List<GitLocalBranch> branches;
}

class GitBranchMutationIssue {
  const GitBranchMutationIssue({
    required this.code,
    this.message = '',
    this.paths = const [],
    this.detail,
  });
  final GitBranchMutationIssueCode code;
  final String message;
  final List<String> paths;
  final String? detail;
}

class GitBranchMutationResult {
  const GitBranchMutationResult({
    required this.ok,
    required this.action,
    required this.summary,
    this.branchName,
    this.didChange = false,
    this.created = false,
    this.issues = const [],
  });
  final bool ok;
  final GitBranchMutationAction action;
  final String? branchName;
  final bool didChange;
  final bool created;
  final GitRepositorySummary summary;
  final List<GitBranchMutationIssue> issues;
}

class GitCommitResult {
  const GitCommitResult({required this.commitHash, required this.summary});
  final String commitHash;
  final GitRepositorySummary summary;
}

class GitPushResult {
  const GitPushResult({
    this.branchName,
    this.trackingBranchName,
    this.remoteName,
    this.setUpstream = false,
  });
  final String? branchName;
  final String? trackingBranchName;
  final String? remoteName;
  final bool setUpstream;
}

class GitGeneratedCommitMessage {
  const GitGeneratedCommitMessage({
    required this.message,
    this.providerId = '',
    this.model = '',
  });
  final String message;
  final String providerId;
  final String model;
}

class GitCommitMessageConversationMessage {
  const GitCommitMessageConversationMessage(this.role, this.content);
  final String role; // 'user' | 'assistant'
  final String content;
}

class GitCommitMessageConversationContext {
  const GitCommitMessageConversationContext({
    this.sessionId,
    this.omittedMessageCount = 0,
    this.messages = const [],
  });
  final String? sessionId;
  final int omittedMessageCount;
  final List<GitCommitMessageConversationMessage> messages;
}

class GitCommitGraphRef {
  const GitCommitGraphRef(this.name, this.kind);
  final String name;
  final GitCommitGraphRefKind kind;
}

class GitCommitGraphCommit {
  const GitCommitGraphCommit({
    required this.hash,
    this.parents = const [],
    this.refs = const [],
    this.subject = '',
    this.authorName,
    this.authoredAtMs,
  });
  final String hash;
  final List<String> parents;
  final List<GitCommitGraphRef> refs;
  final String subject;
  final String? authorName;
  final int? authoredAtMs;
}

class GitCommitGraphResult {
  const GitCommitGraphResult({required this.commits, this.hasMore = false});
  final List<GitCommitGraphCommit> commits;
  final bool hasMore;
}

/// Per-turn / per-task change summary the commit dialog uses to scope the
/// preview to the files touched by the current conversation
/// (`ZCodeTaskChangeSummary` in the original).
class TaskChangeSummary {
  const TaskChangeSummary({
    this.filePaths = const [],
    this.added = 0,
    this.removed = 0,
  });
  final List<String> filePaths;
  final int added;
  final int removed;
}

/// Preview row used by commit / switch-assist dialogs.
class GitCommitPreviewFile {
  const GitCommitPreviewFile({
    required this.stagePath,
    required this.repoRelativePath,
    required this.workspaceRelativePath,
    required this.kind,
    required this.added,
    required this.removed,
  });
  final String stagePath;
  final String repoRelativePath;
  final String workspaceRelativePath;
  final GitChangeKind kind;
  final int added;
  final int removed;

  GitCommitPreviewFile copyWith({
    int? added,
    int? removed,
    GitChangeKind? kind,
  }) => GitCommitPreviewFile(
    stagePath: stagePath,
    repoRelativePath: repoRelativePath,
    workspaceRelativePath: workspaceRelativePath,
    kind: kind ?? this.kind,
    added: added ?? this.added,
    removed: removed ?? this.removed,
  );
}
