/// State machines ported from useGitRepository.ts, useGitBranchSwitcher.ts
/// and GitActionMenu.tsx. They are plain ChangeNotifiers so widgets stay thin
/// and the logic is testable without a widget tree.
library;

import 'package:flutter/foundation.dart';

import 'display.dart';
import 'git_service.dart';
import 'graph_wire.dart';
import 'models.dart';
import 'strings.dart';

typedef GitToast = void Function(String message);

String gitErrorMessage(Object error) {
  if (error is Exception || error is Error) {
    var s = error.toString();
    for (final p in const ['Exception: ', 'Bad state: ', 'StateError: ']) {
      if (s.startsWith(p)) s = s.substring(p.length);
    }
    return s.isEmpty ? error.runtimeType.toString() : s;
  }
  return error.toString();
}

// ------------------------------------------------------------ repository

class GitDiffLoadState {
  const GitDiffLoadState({required this.loading, this.diff});
  final bool loading;
  final GitDiffResult? diff;
}

/// `useGitRepository`: one snapshot shared by the header capsule, the git
/// pane and the action menu.
class GitRepositoryController extends ChangeNotifier {
  GitRepositoryController({required this.service, required this.workspacePath})
    : _summary = GitRepositorySummary(
        workspacePath: workspacePath,
        isGitAvailable: false,
        isRepository: false,
      );

  final GitService service;
  final String workspacePath;

  GitRepositorySummary _summary;
  GitIdentity _identity = const GitIdentity();
  bool _loading = false;
  String? _error;
  int _revision = 0;
  GitChangeSourceId _selected = GitChangeSourceId.unstaged;
  final Map<GitChangeSourceId, GitPaneDataset> _datasets = {
    for (final s in GitChangeSourceId.values)
      s: GitPaneDataset(
        s,
        readonly:
            s == GitChangeSourceId.branch || s == GitChangeSourceId.lastTurn,
      ),
  };
  final Map<String, GitDiffLoadState> _diffs = {};
  final Set<String> _pending = {};
  int _diffGeneration = 0;
  bool _disposed = false;

  GitRepositorySummary get summary => _summary;
  GitIdentity get identity => _identity;
  bool get loading => _loading;
  String? get error => _error;
  int get revision => _revision;
  GitChangeSourceId get selectedSource => _selected;
  GitPaneDataset dataset(GitChangeSourceId id) => _datasets[id]!;
  GitPaneDataset get currentDataset => _datasets[_selected]!;
  Map<String, GitDiffLoadState> get diffs => _diffs;

  List<GitPaneSourceOption> get sourceOptions => [
    for (final id in GitChangeSourceId.values)
      GitPaneSourceOption(
        id,
        count: _datasets[id]!.changes.length,
        readonly:
            id == GitChangeSourceId.branch || id == GitChangeSourceId.lastTurn,
      ),
  ];

  /// +/- totals shown in the header capsule (unstaged + staged, deduped by
  /// path like `getGitDirtyFileCount`).
  ({int added, int removed}) get headerTotals {
    final seen = <String>{};
    final changes = <GitFileChange>[];
    for (final id in [GitChangeSourceId.unstaged, GitChangeSourceId.staged]) {
      for (final c in _datasets[id]!.changes) {
        if (seen.add('${id.name}:${c.path}')) changes.add(c.change);
      }
    }
    return gitChangeTotals(changes);
  }

  int get dirtyFileCount {
    final paths = <String>{};
    for (final id in [GitChangeSourceId.unstaged, GitChangeSourceId.staged]) {
      for (final c in _datasets[id]!.changes) {
        paths.add(c.path);
      }
    }
    return paths.length;
  }

  void selectSource(GitChangeSourceId id) {
    if (_selected == id) return;
    _selected = id;
    notifyListeners();
  }

  /// The caller owns last-turn data (task file snapshots).
  void setLastTurnDataset(GitPaneDataset dataset) {
    _datasets[GitChangeSourceId.lastTurn] = dataset;
    notifyListeners();
  }

  Future<void> refresh() async {
    _loading = true;
    notifyListeners();
    try {
      final r = await service.refresh(
        workspacePath,
        includeIdentity: true,
        includeBranchComparison: true,
      );
      if (_disposed) return;
      _summary = r.summary;
      _identity = r.identity ?? const GitIdentity();
      _datasets[GitChangeSourceId.unstaged] = buildGitPaneDataset(
        GitChangeSourceId.unstaged,
        r.unstagedChanges,
      );
      _datasets[GitChangeSourceId.staged] = buildGitPaneDataset(
        GitChangeSourceId.staged,
        r.stagedChanges,
      );
      _datasets[GitChangeSourceId.branch] = buildGitPaneDataset(
        GitChangeSourceId.branch,
        r.branchComparison?.changes ?? const [],
        comparisonLabel: r.branchComparison?.comparisonLabel,
      );
      _error = null;
      _revision++;
      _diffGeneration++;
      _pending.clear();
      _diffs.clear();
    } catch (e) {
      if (_disposed) return;
      _error = gitErrorMessage(e);
    } finally {
      if (!_disposed) {
        _loading = false;
        notifyListeners();
      }
    }
  }

  /// Lazy per-file diff (GitPane.loadDiffForChange).
  Future<void> loadDiff(
    GitPaneFileChange change,
    GitChangeSourceId source,
  ) async {
    if (source == GitChangeSourceId.lastTurn || change.diff != null) return;
    final key = gitDiffCacheKey(source, change.path);
    if (_pending.contains(key) || _diffs[key]?.diff != null) return;
    _pending.add(key);
    _diffs[key] = GitDiffLoadState(loading: true, diff: _diffs[key]?.diff);
    notifyListeners();
    final gen = _diffGeneration;
    try {
      final d = await service.getDiff(workspacePath, change.path, source);
      if (_disposed || gen != _diffGeneration) return;
      _diffs[key] = GitDiffLoadState(loading: false, diff: d);
    } catch (e) {
      if (_disposed || gen != _diffGeneration) return;
      _diffs[key] = GitDiffLoadState(
        loading: false,
        diff: GitDiffResult(
          path: change.path,
          availability: GitDiffAvailability.unavailable,
          summary: gitErrorMessage(e),
        ),
      );
    } finally {
      _pending.remove(key);
      if (!_disposed) notifyListeners();
    }
  }

  @override
  void dispose() {
    _disposed = true;
    super.dispose();
  }
}

// ------------------------------------------------------------ commit / push

class GitCommitDialogState {
  const GitCommitDialogState({
    required this.summary,
    required this.identity,
    required this.activeTaskChangeSummary,
    required this.stagedFiles,
    required this.unstagedFiles,
  });
  final GitRepositorySummary summary;
  final GitIdentity? identity;
  final TaskChangeSummary? activeTaskChangeSummary;
  final List<GitCommitPreviewFile> stagedFiles;
  final List<GitCommitPreviewFile> unstagedFiles;

  List<GitCommitPreviewFile> files(bool includeUnstaged) =>
      includeUnstaged ? [...unstagedFiles, ...stagedFiles] : stagedFiles;

  List<String> stagePaths(bool includeUnstaged) =>
      files(includeUnstaged).map((f) => f.stagePath).toSet().toList();
}

enum GitCommitActionId { commit, commitAndPush, push }

/// `GitActionMenu` state: commit dialog + push dialog + generation.
class GitActionController extends ChangeNotifier {
  GitActionController({
    required this.service,
    required this.workspacePath,
    required this.strings,
    required this.onRefreshGit,
    required this.toast,
    this.workspaceIdentity,
    this.activeTaskChangeSummary,
    this.conversationContext,
    this.locale,
  });

  final GitService service;
  final String workspacePath;
  GitStrings strings;
  final VoidCallback onRefreshGit;
  final GitToast toast;
  final String? workspaceIdentity;
  final String? locale;
  TaskChangeSummary? activeTaskChangeSummary;
  GitCommitMessageConversationContext? conversationContext;

  GitRepositorySummary summary = const GitRepositorySummary(workspacePath: '');

  bool commitDialogOpen = false;
  bool commitDialogLoading = false;
  GitCommitDialogState? commitState;
  String commitMessage = '';
  String? commitError;
  bool includeUnstaged = true;
  bool generationPending = false;
  bool pushDialogOpen = false;
  String? pushError;
  bool mutationPending = false;
  GitCommitActionId selectedAction = GitCommitActionId.commit;

  bool _disposed = false;

  bool get actionAvailable => canUseGitActionMenu(summary);
  bool get commitEnabled => summary.isDirty;
  bool get pushEnabled => canPushGitBranch(summary);
  bool get triggerPending =>
      mutationPending || generationPending || commitDialogLoading;
  GitActionPrimary? get primaryAction => resolveGitActionMenuPrimaryAction(
    actionAvailable: actionAvailable,
    commitEnabled: commitEnabled,
    pushEnabled: pushEnabled,
  );
  bool get primaryDisabled =>
      !actionAvailable || triggerPending || primaryAction == null;

  String get currentBranchLabel => resolveGitBranchTriggerLabel(
    headRefType: summary.headRefType,
    currentBranchName: summary.branchName,
    detachedLabel: strings.t('git.head.detached'),
    fallbackLabel: strings.t('git.branchSwitcher.label'),
  );

  void _notify() {
    if (!_disposed) notifyListeners();
  }

  void updateSummary(GitRepositorySummary s) {
    summary = s;
    _notify();
  }

  Future<void> primaryPressed() async {
    if (primaryDisabled) return;
    if (primaryAction == GitActionPrimary.push) {
      openPushDialog();
    } else {
      await openCommitDialog();
    }
  }

  void closeCommitDialog() {
    commitDialogOpen = false;
    commitDialogLoading = false;
    commitState = null;
    commitMessage = '';
    commitError = null;
    includeUnstaged = true;
    generationPending = false;
    _notify();
  }

  void openPushDialog() {
    pushError = null;
    pushDialogOpen = true;
    _notify();
  }

  void closePushDialog() {
    pushDialogOpen = false;
    pushError = null;
    _notify();
  }

  Future<void> openCommitDialog() async {
    commitDialogOpen = true;
    commitState = null;
    commitMessage = '';
    commitError = null;
    includeUnstaged = true;
    selectedAction = GitCommitActionId.commit;
    _notify();
    await loadCommitDialogState(resetMessage: true);
  }

  Future<void> loadCommitDialogState({bool resetMessage = false}) async {
    commitDialogLoading = true;
    commitError = null;
    if (resetMessage) commitMessage = '';
    _notify();
    try {
      final r = await service.refresh(workspacePath, includeIdentity: true);
      final unstaged = filterCommitPreviewFilesByCurrentSession(
        files: buildGitBranchCommitPreviewFiles(r.unstagedChanges),
        summary: activeTaskChangeSummary,
        gitSummary: r.summary,
        workspacePath: workspacePath,
      );
      final staged = filterCommitPreviewFilesByCurrentSession(
        files: buildGitBranchCommitPreviewFiles(r.stagedChanges),
        summary: activeTaskChangeSummary,
        gitSummary: r.summary,
        workspacePath: workspacePath,
      );
      commitState = GitCommitDialogState(
        summary: r.summary,
        identity: r.identity,
        activeTaskChangeSummary: activeTaskChangeSummary,
        stagedFiles: staged,
        unstagedFiles: unstaged,
      );
      includeUnstaged = unstaged.isNotEmpty;
      commitDialogLoading = false;
      _notify();
    } catch (e) {
      toast(
        strings.t('git.actionMenu.commitDialog.error.requestFailed', {
          'error': gitErrorMessage(e),
        }),
      );
      closeCommitDialog();
    }
  }

  void setIncludeUnstaged(bool v) {
    includeUnstaged = v;
    _notify();
  }

  void setCommitMessage(String v) {
    commitMessage = v;
    // no notify: the text field owns the text; avoids caret churn.
  }

  void selectAdjacentAction(
    int direction, {
    required bool Function(GitCommitActionId) enabled,
  }) {
    final all = GitCommitActionId.values.where(enabled).toList();
    if (all.isEmpty) return;
    final i = all.indexOf(selectedAction);
    selectedAction = i == -1
        ? all.first
        : all[(i + direction + all.length) % all.length];
    _notify();
  }

  void selectAction(GitCommitActionId id) {
    selectedAction = id;
    _notify();
  }

  Future<String> _generate(GitCommitDialogState st, bool include) async {
    final paths = getCurrentSessionFilePaths(st.activeTaskChangeSummary);
    final r = await service.generateCommitMessage(
      workspacePath,
      workspaceIdentity: workspaceIdentity,
      locale: locale,
      includeUnstaged: include,
      currentSessionFilePaths: paths,
      conversationContext: conversationContext,
    );
    return r.message;
  }

  Future<void> generateMessage() async {
    final st = commitState;
    if (st == null) return;
    if (st.stagePaths(includeUnstaged).isEmpty) {
      commitError = strings.t('git.actionMenu.commitDialog.error.noChanges');
      _notify();
      return;
    }
    commitError = null;
    generationPending = true;
    _notify();
    try {
      commitMessage = await _generate(st, includeUnstaged);
      messageGeneratedTick++;
    } catch (_) {
      commitError = strings.t(
        'git.actionMenu.commitDialog.error.generateFailed',
      );
    } finally {
      generationPending = false;
      _notify();
    }
  }

  /// Bumped when [commitMessage] is replaced from outside the text field so
  /// the widget can sync its TextEditingController.
  int messageGeneratedTick = 0;

  Future<GitPushResult> _push({bool showToast = true}) async {
    final r = await service.push(workspacePath);
    if (showToast) {
      final t = (r.trackingBranchName?.trim().isNotEmpty ?? false)
          ? r.trackingBranchName!.trim()
          : (r.branchName?.trim().isNotEmpty ?? false)
          ? r.branchName!.trim()
          : currentBranchLabel;
      toast(
        strings.t('git.actionMenu.pushDialog.toast.success', {'target': t}),
      );
    }
    return r;
  }

  Future<void> commitAction({bool pushAfterCommit = false}) async {
    final st = commitState;
    if (st == null) return;
    if (!hasGitCommitIdentity(st.identity)) {
      commitError = strings.t('git.actionMenu.commitDialog.identityMissing');
      _notify();
      return;
    }
    final include = includeUnstaged;
    final stagePaths = st.stagePaths(include);
    final pathsToStage = include ? stagePaths : <String>[];
    if (stagePaths.isEmpty) {
      commitError = strings.t('git.actionMenu.commitDialog.error.noChanges');
      _notify();
      return;
    }
    var message = commitMessage.trim();
    if (message.isEmpty) {
      commitError = null;
      generationPending = true;
      _notify();
      try {
        message = await _generate(st, include);
        commitMessage = message;
        messageGeneratedTick++;
      } catch (_) {
        commitError = strings.t(
          'git.actionMenu.commitDialog.error.generateFailed',
        );
        generationPending = false;
        _notify();
        return;
      }
      generationPending = false;
    }
    commitError = null;
    mutationPending = true;
    _notify();
    var committed = false;
    try {
      if (pathsToStage.isNotEmpty) {
        await service.stagePaths(workspacePath, pathsToStage);
      }
      await service.commit(
        workspacePath,
        message: message,
        paths: stagePaths,
        stagedOnly: !include,
      );
      committed = true;
      if (pushAfterCommit) await _push(showToast: false);
      toast(
        strings.t(
          pushAfterCommit
              ? 'git.actionMenu.commitDialog.toast.commitAndPushSuccess'
              : 'git.actionMenu.commitDialog.toast.success',
        ),
      );
      closeCommitDialog();
      onRefreshGit();
    } catch (e) {
      commitError = strings.t(
        committed && pushAfterCommit
            ? 'git.actionMenu.commitDialog.error.pushAfterCommitFailed'
            : 'git.actionMenu.commitDialog.error.requestFailed',
        {'error': gitErrorMessage(e)},
      );
      if (committed) onRefreshGit();
    } finally {
      mutationPending = false;
      _notify();
    }
  }

  Future<void> submitPush() async {
    if (!pushEnabled) return;
    mutationPending = true;
    pushError = null;
    _notify();
    try {
      await _push();
      closePushDialog();
      onRefreshGit();
    } catch (e) {
      // Raw git output only: it is rendered as a pure LTR island. The
      // localized text lives in the banner above it.
      pushError = gitErrorMessage(e);
    } finally {
      mutationPending = false;
      _notify();
    }
  }

  /// "Push" row inside the commit dialog: closes it and opens the push one.
  void pushOnly() {
    closeCommitDialog();
    openPushDialog();
  }

  @override
  void dispose() {
    _disposed = true;
    super.dispose();
  }
}

// ------------------------------------------------------------ branch switcher

class GitBranchSwitcherController extends ChangeNotifier {
  GitBranchSwitcherController({
    required this.service,
    required this.workspacePath,
    required this.strings,
    required this.onRefreshGit,
    required this.toast,
  });

  final GitService service;
  final String workspacePath;
  GitStrings strings;
  final VoidCallback onRefreshGit;
  final GitToast toast;

  bool open = false;
  bool createDialogOpen = false;
  String createBranchName = '';
  String commitMessage = '';
  String? commitError;
  GitBranchSwitchAssistStep? assistStep;
  GitBranchSwitchAssistState? assistState;
  GitLocalBranchListResult? branchesResult;
  bool loadingBranches = false;
  bool mutationPending = false;
  bool _disposed = false;

  void _notify() {
    if (!_disposed) notifyListeners();
  }

  Future<void> setOpen(bool v) async {
    open = v;
    _notify();
    if (v) await loadBranches();
  }

  void setCreateDialogOpen(bool v) {
    createDialogOpen = v;
    if (!v) createBranchName = '';
    _notify();
  }

  void setCreateBranchName(String v) {
    createBranchName = v;
    _notify();
  }

  void setCommitMessage(String v) => commitMessage = v;

  void resetAssist() {
    assistStep = null;
    assistState = null;
    commitMessage = '';
    commitError = null;
    _notify();
  }

  Future<void> loadBranches() async {
    loadingBranches = true;
    _notify();
    try {
      branchesResult = await service.getLocalBranches(workspacePath);
    } catch (e) {
      toast(
        strings.t('git.branchSwitcher.error.requestFailed', {
          'error': gitErrorMessage(e),
        }),
      );
    } finally {
      loadingBranches = false;
      _notify();
    }
  }

  void _notifyMutationFailure(GitBranchMutationResult r) {
    final issue = primaryGitBranchIssue(r.issues);
    if (issue == null) {
      toast(strings.t('git.branchSwitcher.error.unknown'));
      return;
    }
    final id = resolveGitBranchIssueMessageId(issue);
    if (id != null) {
      final s = summarizeGitBranchIssuePaths(issue.paths);
      toast(
        strings.t(id, {
          'branchName': issue.detail ?? r.branchName ?? '',
          'paths': formatGitBranchIssuePathList(
            s.visiblePaths,
            comma: strings.listComma,
            and: strings.listAnd,
          ),
          'extraPaths': s.remainingCount > 0
              ? strings.moreFiles(s.remainingCount)
              : '',
        }),
      );
      return;
    }
    final fallback = (issue.detail?.trim().isNotEmpty ?? false)
        ? issue.detail!.trim()
        : issue.message.trim();
    toast(
      fallback.isNotEmpty
          ? fallback
          : strings.t('git.branchSwitcher.error.unknown'),
    );
  }

  Future<GitBranchSwitchAssistState?> _buildAssist(
    GitBranchMutationResult result,
  ) async {
    final issue = primaryGitBranchIssue(result.issues);
    if (issue == null ||
        !isGitBranchCommitAssistIssue(issue.code) ||
        result.branchName == null) {
      return null;
    }
    List<GitFileChange> safe(Object? v) =>
        v is List<GitFileChange> ? v : const [];
    final results = await Future.wait<Object?>([
      service
          .getChanges(workspacePath, GitChangeSourceId.unstaged)
          .then<Object?>((v) => v, onError: (_) => null),
      service
          .getChanges(workspacePath, GitChangeSourceId.staged)
          .then<Object?>((v) => v, onError: (_) => null),
      service
          .getIdentity(workspacePath)
          .then<Object?>((v) => v, onError: (_) => null),
    ]);
    final files = buildGitBranchCommitPreviewFiles([
      ...safe(results[0]),
      ...safe(results[1]),
    ]);
    final affected = selectGitBranchAffectedFiles(
      files: files,
      issuePaths: issue.paths,
    );
    final stagePaths = <String>{
      ...files.map((f) => f.stagePath),
      ...issue.paths,
    }.toList();
    final t = getGitBranchCommitTotals(files);
    return GitBranchSwitchAssistState(
      targetBranchName: result.branchName!,
      currentBranchName: result.summary.branchName,
      issue: issue,
      affectedFiles: affected,
      commitFiles: files,
      stagePaths: stagePaths,
      fileCount: t.fileCount,
      totalAdded: t.totalAdded,
      totalRemoved: t.totalRemoved,
      identity: results[2] is GitIdentity ? results[2] as GitIdentity : null,
    );
  }

  Future<void> _handleResult(GitBranchMutationResult r) async {
    if (!r.ok) {
      final assist = await _buildAssist(r);
      if (assist != null) {
        open = false;
        createDialogOpen = false;
        commitError = null;
        commitMessage = '';
        assistState = assist;
        assistStep = GitBranchSwitchAssistStep.blocked;
        _notify();
        return;
      }
      _notifyMutationFailure(r);
      return;
    }
    final id = resolveGitBranchSuccessMessageId(r);
    if (id != null && r.branchName != null) {
      toast(strings.t(id, {'branchName': r.branchName}));
    }
    open = false;
    createDialogOpen = false;
    createBranchName = '';
    assistStep = null;
    assistState = null;
    commitMessage = '';
    commitError = null;
    final cur = branchesResult;
    if (cur != null) {
      branchesResult = GitLocalBranchListResult(
        headRefType: r.summary.headRefType,
        currentBranchName: r.summary.branchName,
        branches: [
          for (final b in cur.branches)
            GitLocalBranch(
              name: b.name,
              upstreamName: b.upstreamName,
              commitHash: b.commitHash,
              commitTimestampMs: b.commitTimestampMs,
              isCurrent:
                  r.summary.branchName != null &&
                  b.name == r.summary.branchName,
            ),
        ],
      );
    }
    _notify();
    if (r.didChange || r.created) onRefreshGit();
  }

  Future<void> switchBranch(String target) async {
    open = false;
    mutationPending = true;
    _notify();
    try {
      await _handleResult(await service.switchBranch(workspacePath, target));
    } catch (e) {
      toast(
        strings.t('git.branchSwitcher.error.requestFailed', {
          'error': gitErrorMessage(e),
        }),
      );
    } finally {
      mutationPending = false;
      _notify();
    }
  }

  Future<void> createBranchAndSwitch() async {
    final name = createBranchName.trim();
    if (name.isEmpty) {
      toast(strings.t('git.branchSwitcher.error.invalidBranchName'));
      return;
    }
    mutationPending = true;
    _notify();
    try {
      await _handleResult(
        await service.createBranchAndSwitch(workspacePath, name),
      );
    } catch (e) {
      toast(
        strings.t('git.branchSwitcher.error.requestFailed', {
          'error': gitErrorMessage(e),
        }),
      );
    } finally {
      mutationPending = false;
      _notify();
    }
  }

  void openSwitchCommitDialog() {
    commitError = null;
    assistStep = GitBranchSwitchAssistStep.commit;
    _notify();
  }

  Future<void> commitAndSwitchBranch() async {
    final st = assistState;
    if (st == null) return;
    if (!hasGitCommitIdentity(st.identity)) {
      commitError = strings.t(
        'git.branchSwitcher.commitDialog.identityMissing',
      );
      _notify();
      return;
    }
    final message = commitMessage.trim().isNotEmpty
        ? commitMessage.trim()
        : buildGitBranchAutoCommitMessage(st.targetBranchName);
    commitError = null;
    mutationPending = true;
    _notify();
    try {
      if (st.stagePaths.isNotEmpty) {
        await service.stagePaths(workspacePath, st.stagePaths);
      }
      await service.commit(workspacePath, message: message);
      onRefreshGit();
      await _handleResult(
        await service.switchBranch(workspacePath, st.targetBranchName),
      );
    } catch (e) {
      commitError = strings.t(
        'git.branchSwitcher.commitDialog.error.requestFailed',
        {'error': gitErrorMessage(e)},
      );
    } finally {
      mutationPending = false;
      _notify();
    }
  }

  @override
  void dispose() {
    _disposed = true;
    super.dispose();
  }
}

// ------------------------------------------------------------ graph

const gitGraphPageSize = 200;

class GitGraphController extends ChangeNotifier {
  GitGraphController({
    required this.service,
    required this.workspacePath,
    required this.strings,
    required this.toast,
    this.useCursor = false,
  });

  final GitService service;
  final String workspacePath;
  GitStrings strings;
  final GitToast toast;

  /// Page with `afterHash` (cheap, no O(skip) cost) when [service] is a
  /// [GitGraphCursorService]. Exact only for a linear or main lane; keep the
  /// default (skip) for exhaustive multi-ref history. A failed cursor page
  /// falls back to skip once, then the cursor stays off for this controller.
  bool useCursor;

  bool loading = false;
  bool loadingMore = false;
  bool refreshing = false;
  String? errorMessage;
  List<GitCommitGraphCommit> commits = const [];
  bool hasMore = false;
  String? selectedHash;
  bool _disposed = false;

  void _notify() {
    if (!_disposed) notifyListeners();
  }

  Future<void> loadInitial() async {
    loading = true;
    loadingMore = false;
    refreshing = false;
    errorMessage = null;
    commits = const [];
    hasMore = false;
    selectedHash = null;
    _notify();
    try {
      final r = await service.getCommitGraph(
        workspacePath,
        maxCount: gitGraphPageSize,
        skip: 0,
      );
      commits = r.commits;
      hasMore = r.hasMore;
      selectedHash = r.commits.isEmpty ? null : r.commits.first.hash;
    } catch (e) {
      errorMessage = strings.t('gitGraph.error.requestFailed', {
        'error': gitErrorMessage(e),
      });
    } finally {
      loading = false;
      _notify();
    }
  }

  Future<void> refresh() async {
    if (loading || loadingMore || refreshing) return;
    refreshing = true;
    errorMessage = null;
    _notify();
    try {
      final r = await service.getCommitGraph(
        workspacePath,
        maxCount: gitGraphPageSize,
        skip: 0,
      );
      commits = r.commits;
      hasMore = r.hasMore;
      selectedHash = r.commits.isEmpty ? null : r.commits.first.hash;
    } catch (e) {
      toast(strings.t('gitGraph.refreshFailed', {'error': gitErrorMessage(e)}));
    } finally {
      refreshing = false;
      _notify();
    }
  }

  Future<void> loadMore() async {
    if (loading || loadingMore || refreshing || !hasMore) return;
    loadingMore = true;
    errorMessage = null;
    _notify();
    try {
      GitCommitGraphResult r;
      final svc = service;
      if (svc case GitGraphCursorService cursorSvc
          when useCursor && isValidGitCursor(commits.lastOrNull?.hash)) {
        try {
          r = await cursorSvc.getCommitGraphAfter(
            workspacePath,
            afterHash: commits.last.hash,
            maxCount: gitGraphPageSize,
          );
        } catch (_) {
          useCursor = false; // unknown cursor: fall back to skip
          r = await service.getCommitGraph(
            workspacePath,
            maxCount: gitGraphPageSize,
            skip: commits.length,
          );
        }
      } else {
        r = await service.getCommitGraph(
          workspacePath,
          maxCount: gitGraphPageSize,
          skip: commits.length,
        );
      }
      final seen = {for (final c in commits) c.hash};
      commits = [...commits, ...r.commits.where((c) => !seen.contains(c.hash))];
      hasMore = r.hasMore;
    } catch (e) {
      errorMessage = strings.t('gitGraph.error.requestFailed', {
        'error': gitErrorMessage(e),
      });
    } finally {
      loadingMore = false;
      _notify();
    }
  }

  void select(String hash) {
    selectedHash = hash;
    _notify();
  }

  @override
  void dispose() {
    _disposed = true;
    super.dispose();
  }
}
