import 'models.dart';

/// The only surface the Git UI talks to. The state-transport track
/// implements it over the REEV protocol (`IGitService` in the original).
/// Every method may throw; the UI shows `error.toString()` the way the
/// original shows `getErrorMessage(error)`.
abstract interface class GitService {
  Future<GitRefreshResult> refresh(
    String workspacePath, {
    bool includeIdentity = false,
    bool includeBranchComparison = false,
  });

  /// [sourceId] is `unstaged` or `staged`.
  Future<List<GitFileChange>> getChanges(
    String workspacePath,
    GitChangeSourceId sourceId,
  );

  Future<GitDiffResult> getDiff(
    String workspacePath,
    String path,
    GitChangeSourceId sourceId,
  );

  Future<GitIdentity> getIdentity(String workspacePath);

  Future<GitLocalBranchListResult> getLocalBranches(String workspacePath);

  Future<GitBranchMutationResult> switchBranch(
    String workspacePath,
    String targetBranchName,
  );

  Future<GitBranchMutationResult> createBranchAndSwitch(
    String workspacePath,
    String branchName,
  );

  Future<void> stagePaths(String workspacePath, List<String> paths);

  Future<GitCommitResult> commit(
    String workspacePath, {
    required String message,
    List<String>? paths,
    bool stagedOnly = false,
  });

  Future<GitGeneratedCommitMessage> generateCommitMessage(
    String workspacePath, {
    String? workspaceIdentity,
    String? locale,
    bool includeUnstaged = true,
    List<String>? currentSessionFilePaths,
    GitCommitMessageConversationContext? conversationContext,
  });

  Future<GitPushResult> push(String workspacePath);

  Future<GitCommitGraphResult> getCommitGraph(
    String workspacePath, {
    int maxCount = 50,
    int skip = 0,
  });
}
