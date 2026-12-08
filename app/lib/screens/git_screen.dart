import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_git/reev_git.dart';

import '../shell/app_state.dart';
import '../shell/code_theme.dart';
import '../shell/services.dart';
import '../shell/side_pane_drawer.dart';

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
    this.onOpenHistory,
    this.onOpenGraph,
    this.onOpenWorktrees,
    this.onRevealInFileTree,
  });
  final String workspacePath;
  final GitService service;
  final void Function(GitFileChange change)? onOpenFile;

  /// Opens the repository's history. Null hides the action rather than
  /// showing a button that does nothing.
  final VoidCallback? onOpenHistory;

  /// Opens the repository's commit graph. Null hides the action.
  final VoidCallback? onOpenGraph;

  /// Opens the worktree sheet. Null hides the action.
  final VoidCallback? onOpenWorktrees;

  /// Reveals a changed file in the Files tab. Null hides the row rather than
  /// offering an action that cannot fire.
  final void Function(GitFileChange change)? onRevealInFileTree;
  @override
  ConsumerState<GitScreen> createState() => _GitScreenState();
}

class _GitScreenState extends ConsumerState<GitScreen> {
  late final GitRepositoryController _c = GitRepositoryController(
      service: widget.service, workspacePath: widget.workspacePath);
  final GitReviewNotesController _notes = GitReviewNotesController();
  GitActionController? _actions;

  @override
  void initState() {
    super.initState();
    // The controller's summary starts as a "nothing asked yet" seed, and the
    // pane reads that seed as the host's answer: without this first pull the
    // git tab tells the user git is not available on a device where it works.
    // The file-watcher listener below only fires on later changes.
    _c.refresh();
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    // Commit/push dialog controller (GitActionMenu.tsx port); needs context
    // for strings + toast, so it is built here rather than in field init.
    if (_actions == null) {
      _actions = GitActionController(
        service: widget.service,
        workspacePath: widget.workspacePath,
        strings: GitStrings.of(context),
        onRefreshGit: _c.refresh,
        toast: (m) => showGitToast(context, m),
      );
    } else {
      _actions!.strings = GitStrings.of(context);
    }
  }

  @override
  void dispose() {
    _actions?.dispose();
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
      child: Column(children: [
        // Workspace-header git controls (delta-28): branch switcher +
        // commit/push action, matching WorkspaceHeaderSections.tsx.
        ListenableBuilder(
          listenable: _c,
          builder: (context, _) => Padding(
            padding: const EdgeInsets.fromLTRB(12, 8, 12, 4),
            child: Row(children: [
              Expanded(
                child: GitBranchSwitcher(
                  service: widget.service,
                  workspacePath: widget.workspacePath,
                  summary: _c.summary,
                  dirtyFileCount: _c.dirtyFileCount,
                  onRefreshGit: _c.refresh,
                ),
              ),
              const SizedBox(width: 8),
              if (widget.onOpenHistory != null)
                PaneRoundButton(
                  k: 'gitHistory',
                  icon: Icons.history,
                  label: GitStrings.of(context).t('git.history.title'),
                  onTap: widget.onOpenHistory!,
                ),
              if (widget.onOpenGraph != null)
                PaneRoundButton(
                  k: 'gitGraph',
                  icon: Icons.account_tree_outlined,
                  label: GitStrings.of(context).t('gitGraph.title'),
                  onTap: widget.onOpenGraph!,
                ),
              if (widget.onOpenWorktrees != null)
                PaneRoundButton(
                  k: 'gitWorktrees',
                  icon: Icons.folder_copy_outlined,
                  label: GitStrings.of(context).t('git.worktree.title'),
                  onTap: widget.onOpenWorktrees!,
                ),
              if (_actions != null)
                GitActionButton(
                  controller: _actions!,
                  service: widget.service,
                  workspacePath: widget.workspacePath,
                  onRefreshGit: _c.refresh,
                  iconOnly: true,
                ),
            ]),
          ),
        ),
        Expanded(
          child: GitPane(
            controller: _c,
            // Appearance > Code: the expanded file's diff follows the same
            // settings as the diff tab and the code viewer.
            fontSize: ref.watch(codeFontSizeProvider),
            showLineNumbers: ref.watch(codeShowLineNumbersProvider),
            wrapLongLines: ref.watch(codeWrapLongLinesProvider),
            spanBuilder: codeThemeDiffSpans(activeCodePalette(ref, context)),
            // The clipboard factory, not the bare constructor: the bare one
            // leaves both copy actions null, so the change menu offered two
            // rows that could never act.
            actions: GitFileActions.clipboard(
              workspacePath: widget.workspacePath,
              onOpenFile: widget.onOpenFile,
              revealInFileTree: widget.onRevealInFileTree,
            ),
            reviewNotes: _notes,
          ),
        ),
      ]),
    );
  }
}
