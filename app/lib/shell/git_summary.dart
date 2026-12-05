import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_git/reev_git.dart';

import 'host_services.dart';

/// Line-level change totals for one worktree, for the status card's Git line
/// (reference `gitWorktreeChangeSummary`). The reference reads a separate
/// worktree-change summary; this app's source is `host/git/refresh`, whose
/// per-file rows carry the added/removed counts but whose repository summary
/// does not, so the totals are summed here.
class GitWorktreeSummary {
  const GitWorktreeSummary({
    required this.files,
    required this.added,
    required this.removed,
  });
  final int files;
  final int added;
  final int removed;
}

/// Null means "nothing to say": not a repository, no line-level change, no
/// transport, or a failed read. A failed read must never be rendered as
/// "0 changes" - those are different claims.
final gitWorktreeSummaryProvider =
    FutureProvider.autoDispose.family<GitWorktreeSummary?, String>(
        (ref, workspacePath) async {
  final rpc = ref.watch(hostRpcProvider);
  if (rpc == null || workspacePath.isEmpty) return null;
  try {
    final res = await RpcGitService(rpc).refresh(workspacePath);
    if (!res.summary.isGitAvailable || !res.summary.isRepository) return null;
    final all = <GitFileChange>[
      ...res.unstagedChanges,
      ...res.stagedChanges,
    ];
    if (all.isEmpty) return null;
    var added = 0;
    var removed = 0;
    for (final c in all) {
      added += c.added;
      removed += c.removed;
    }
    // Reference buildGitModel: a repository with no line-level change gets no
    // Git model at all, so a clean repo does not hang a card in the corner.
    if (added + removed <= 0) return null;
    return GitWorktreeSummary(files: all.length, added: added, removed: removed);
  } catch (_) {
    return null;
  }
});
