import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_git/reev_git.dart';

import '../shell/services.dart';

/// Placeholder GitService until the backend track supplies the protocol
/// implementation. Every call fails with an explicit message (the UI shows
/// the error text), never fake data.
class UnimplementedGitService implements GitService {
  const UnimplementedGitService();
  Future<T> _no<T>() =>
      Future<T>.error(UnimplementedError('GitService is not connected yet'));

  @override
  Future<GitRefreshResult> refresh(String w,
          {bool includeIdentity = false, bool includeBranchComparison = false}) =>
      _no();
  @override
  Future<List<GitFileChange>> getChanges(String w, GitChangeSourceId s) => _no();
  @override
  Future<GitDiffResult> getDiff(String w, String p, GitChangeSourceId s) => _no();
  @override
  Future<GitIdentity> getIdentity(String w) => _no();
  @override
  Future<GitLocalBranchListResult> getLocalBranches(String w) => _no();
  @override
  Future<GitBranchMutationResult> switchBranch(String w, String b) => _no();
  @override
  Future<GitBranchMutationResult> createBranchAndSwitch(String w, String b) => _no();
  @override
  Future<void> stagePaths(String w, List<String> p) => _no();
  @override
  Future<GitCommitResult> commit(String w,
          {required String message, List<String>? paths, bool stagedOnly = false}) =>
      _no();
  @override
  Future<GitGeneratedCommitMessage> generateCommitMessage(String w,
          {String? workspaceIdentity,
          String? locale,
          bool includeUnstaged = true,
          List<String>? currentSessionFilePaths,
          GitCommitMessageConversationContext? conversationContext}) =>
      _no();
  @override
  Future<GitPushResult> push(String w) => _no();
  @override
  Future<GitCommitGraphResult> getCommitGraph(String w,
          {int maxCount = 50, int skip = 0}) =>
      _no();
}

/// Git side-pane content. [onOpenFile] is the "open file" hook: the host maps
/// it to the side pane's code viewer tab.
class GitScreen extends ConsumerStatefulWidget {
  const GitScreen({
    super.key,
    required this.workspacePath,
    this.service = const UnimplementedGitService(),
    this.onOpenFile,
  });
  final String workspacePath;
  final GitService service;
  final void Function(GitFileChange change)? onOpenFile;
  @override
  ConsumerState<GitScreen> createState() => _GitScreenState();
}

class _GitScreenState extends ConsumerState<GitScreen> {
  late final GitRepositoryController _c = GitRepositoryController(
      service: widget.service, workspacePath: widget.workspacePath);
  final GitReviewNotesController _notes = GitReviewNotesController();

  @override
  void dispose() {
    _c.dispose();
    _notes.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    // File-watcher push events re-pull the repository state (debounced).
    ref.listen(workspaceFsTickProvider, (_, _) => _c.refresh());
    return ColoredBox(
        color: context.colors.background,
        child: GitPane(
          controller: _c,
          actions: GitFileActions(onOpenFile: widget.onOpenFile),
          reviewNotes: _notes,
        ));
  }
}
