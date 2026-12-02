import 'package:flutter/foundation.dart';

import 'controllers.dart';
import 'strings.dart';

class GitWorktree {
  const GitWorktree({
    required this.path,
    required this.head,
    this.branch,
    this.isMain = false,
    this.isCurrent = false,
    this.locked = false,
    this.prunable = false,
  });
  final String path;
  final String head;

  /// Short branch name; null when detached.
  final String? branch;
  final bool isMain;
  final bool isCurrent;
  final bool locked;
  final bool prunable;
  bool get detached => branch == null;
  bool get canRemove => !isMain && !isCurrent && !locked;
}

abstract interface class GitWorktreeService {
  Future<List<GitWorktree>> listWorktrees(String workspacePath);

  /// `git worktree add`. [createBranch] adds `-b`.
  Future<void> addWorktree(
    String workspacePath,
    String path, {
    required String branch,
    bool createBranch = true,
  });

  /// `git worktree remove`. Never forces unless [force].
  Future<void> removeWorktree(
    String workspacePath,
    String path, {
    bool force = false,
  });
}

class GitWorktreeController extends ChangeNotifier {
  GitWorktreeController({
    required this.service,
    required this.workspacePath,
    required this.strings,
  });
  final GitWorktreeService service;
  final String workspacePath;
  GitStrings strings;

  bool loading = false;
  bool busy = false;
  String? errorMessage;
  List<GitWorktree> worktrees = const [];
  bool _disposed = false;

  /// Sibling directory of the main worktree: `<repo>-<branch>`.
  String suggestPath(String branch) {
    final main = worktrees.firstWhere(
      (w) => w.isMain,
      orElse: () => worktrees.isEmpty
          ? GitWorktree(path: workspacePath, head: '', isMain: true)
          : worktrees.first,
    );
    final p = main.path.replaceAll(RegExp(r'/+$'), '');
    final i = p.lastIndexOf('/');
    final parent = i <= 0 ? '' : p.substring(0, i);
    final repo = p.substring(i + 1);
    final slug = branch.trim().replaceAll(RegExp(r'[^A-Za-z0-9._-]+'), '-');
    return '$parent/$repo-$slug';
  }

  static bool validBranch(String b) {
    final s = b.trim();
    return s.isNotEmpty &&
        !s.startsWith('-') &&
        !s.contains('..') &&
        !s.contains(RegExp(r'[\s~^:?*\[\\]')) &&
        !s.endsWith('/') &&
        !s.endsWith('.lock');
  }

  Future<void> refresh() async {
    loading = true;
    errorMessage = null;
    _notify();
    try {
      worktrees = await service.listWorktrees(workspacePath);
    } catch (e) {
      errorMessage = _err(e);
    } finally {
      loading = false;
      _notify();
    }
  }

  Future<bool> add(String branch, {bool createBranch = true}) async {
    if (busy || !validBranch(branch)) return false;
    busy = true;
    errorMessage = null;
    _notify();
    try {
      await service.addWorktree(
        workspacePath,
        suggestPath(branch),
        branch: branch.trim(),
        createBranch: createBranch,
      );
      worktrees = await service.listWorktrees(workspacePath);
      return true;
    } catch (e) {
      errorMessage = _err(e);
      return false;
    } finally {
      busy = false;
      _notify();
    }
  }

  Future<bool> remove(GitWorktree w, {bool force = false}) async {
    if (busy || !w.canRemove) return false;
    busy = true;
    errorMessage = null;
    _notify();
    try {
      await service.removeWorktree(workspacePath, w.path, force: force);
      worktrees = await service.listWorktrees(workspacePath);
      return true;
    } catch (e) {
      errorMessage = _err(e);
      return false;
    } finally {
      busy = false;
      _notify();
    }
  }

  String _err(Object e) =>
      strings.t('git.worktree.error', {'error': gitErrorMessage(e)});

  void _notify() {
    if (!_disposed) notifyListeners();
  }

  @override
  void dispose() {
    _disposed = true;
    super.dispose();
  }
}
