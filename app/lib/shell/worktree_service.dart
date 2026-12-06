import 'package:reev_git/reev_git.dart';

import 'host_services.dart';

/// [GitWorktreeService] over the hub `git` channel. The three methods and their
/// payloads are the contract the backend serves (`services/git_blame_worktree.rs`):
/// `listWorktrees {workspacePath}`, `addWorktree {workspacePath, path, branch,
/// createBranch}` and `removeWorktree {workspacePath, path, force}`.
GitWorktreeService worktreeService(HostRpc rpc) =>
    GitWorktreeChannelService((method, params) => rpc('host/git/$method', params));

/// Stands in when the hub is not connected: the sheet shows the failure instead
/// of claiming the repository has no other worktrees.
class UnimplementedWorktreeService implements GitWorktreeService {
  const UnimplementedWorktreeService();

  Future<T> _no<T>() =>
      Future<T>.error(UnimplementedError('the git channel is not connected'));

  @override
  Future<List<GitWorktree>> listWorktrees(String workspacePath) => _no();

  @override
  Future<void> addWorktree(
    String workspacePath,
    String path, {
    required String branch,
    bool createBranch = true,
  }) => _no();

  @override
  Future<void> removeWorktree(
    String workspacePath,
    String path, {
    bool force = false,
  }) => _no();
}
