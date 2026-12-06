import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_git/reev_git.dart';

import 'host_services.dart';

/// Conflict resolution for one file, as a side-pane tab.
///
/// This surface is ours, not the original app's: the reference folds a
/// conflicted file into the unstaged list and shows its markers as diff text,
/// with nothing that resolves them (`packages/reev_git/README.md`).
class ConflictPane extends ConsumerStatefulWidget {
  const ConflictPane({
    super.key,
    required this.workspacePath,
    required this.path,
    required this.service,
    this.onResolved,
  });

  final String workspacePath;
  final String path;
  final GitConflictService service;

  /// Called once the file is written and staged. The host closes the tab, so
  /// the user lands back on the git pane; that is the feedback.
  final VoidCallback? onResolved;

  @override
  ConsumerState<ConflictPane> createState() => _ConflictPaneState();
}

class _ConflictPaneState extends ConsumerState<ConflictPane> {
  GitConflictController? _controller;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final c = _controller;
    if (c == null) {
      // Strings and the toast need a context, so the controller is built
      // here rather than in a field initializer.
      _controller = GitConflictController(
        service: widget.service,
        workspacePath: widget.workspacePath,
        strings: GitStrings.of(context),
        toast: (m) => showGitToast(context, m),
      );
      _controller!.open(widget.path);
    } else {
      c.strings = GitStrings.of(context);
    }
  }

  @override
  void dispose() {
    _controller?.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final c = _controller;
    if (c == null) return const SizedBox.shrink();
    return ColoredBox(
      color: context.colors.background,
      child: ListenableBuilder(
        listenable: c,
        builder: (context, _) {
          if (!c.loading && c.errorMessage == null && c.hunks.isEmpty) {
            // A binary or otherwise unmergeable file: the hub reports no hunks,
            // so there is nothing to choose and nothing that can be resolved
            // here. Say that instead of drawing an empty pane.
            return Padding(
              padding: const EdgeInsetsDirectional.all(ReevSpacing.s3),
              child: GitNotice(
                key: const Key('conflict-no-hunks'),
                message: GitStrings.of(context).t('git.conflict.noHunks'),
              ),
            );
          }
          return GitConflictFileView(
            controller: c,
            onResolved: widget.onResolved,
          );
        },
      ),
    );
  }
}

/// [GitConflictService] over the hub `git` channel. The four methods and their
/// payloads are the contract the backend serves (`services/git_conflict.rs`):
/// `listConflicts {workspacePath}`, `getConflictHunks {workspacePath, path}`,
/// `resolveHunk {workspacePath, path, hunkIndex, choice, manualText?}` and
/// `markResolved {workspacePath, path}`.
GitConflictService conflictService(HostRpc rpc) => GitConflictChannelService(
  (method, params) => rpc('host/git/$method', params),
);

/// Stands in when the hub is not connected: the pane shows the service's own
/// failure instead of pretending the file has no conflicts.
class UnimplementedConflictService implements GitConflictService {
  const UnimplementedConflictService();

  Future<T> _no<T>() =>
      Future<T>.error(UnimplementedError('the git channel is not connected'));

  @override
  Future<List<GitConflictFile>> listConflicts(String workspacePath) => _no();

  @override
  Future<List<GitConflictHunk>> getConflictHunks(
    String workspacePath,
    String path,
  ) => _no();

  @override
  Future<void> resolveHunk(
    String workspacePath,
    String path,
    int hunkIndex,
    GitConflictChoice choice, {
    String? manualText,
  }) => _no();

  @override
  Future<void> markResolved(String workspacePath, String path) => _no();
}
