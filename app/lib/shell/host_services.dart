import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_file_explorer/reev_file_explorer.dart' as fx;
import 'package:reev_git/reev_git.dart';
import 'package:reev_state/reev_state.dart' as rs;

/// Raw hub call: method `host/<channel>/<command>` with an object payload.
typedef HostRpc = Future<Object?> Function(String method, Map<String, dynamic> params);

/// Null until a WS transport is connected (tests and fixtures have none).
final hostRpcProvider = Provider<HostRpc?>((ref) {
  final t = ref.watch(rs.conversationTransportProvider);
  return t is rs.ReevWsConversationTransport ? t.call : null;
});

/// Raw hub call for handlers that take a positional argument array
/// (`params: [arg0, ...]`), e.g. the `usage` and `workflow` channels. An object
/// payload there fails with "params must be an argument array".
typedef HostRpcArgs = Future<Object?> Function(String method, List<Object?> args);

final hostRpcArgsProvider = Provider<HostRpcArgs?>((ref) {
  final t = ref.watch(rs.conversationTransportProvider);
  return t is rs.ReevWsConversationTransport ? t.callArgs : null;
});

Map<String, dynamic> _map(Object? o) => o is Map ? o.cast<String, dynamic>() : const {};
List<Map<String, dynamic>> _list(Object? o) =>
    o is List ? [for (final e in o) _map(e)] : const [];

/// `file` channel adapter for the explorer tree (readdir + git overlay).
class RpcFileTreeSource implements fx.FileTreeDataSource {
  RpcFileTreeSource(this.rpc, this.workspacePath);
  final HostRpc rpc;
  final String workspacePath;

  @override
  Future<List<fx.TreeNode>> readDirectory(String path, int childDepth) async {
    Object? res;
    try {
      res = await rpc('host/file/readdir', {'path': path, 'includeHidden': true});
    } catch (e) {
      // First run: the workspace directory does not exist yet. An absent root
      // is an empty tree, not an error panel; other failures still surface.
      final root = path == workspacePath || path == '.' || path.isEmpty;
      if (root && RegExp(r'not.?found|no such|enoent|does not exist|missing',
              caseSensitive: false)
          .hasMatch('$e')) {
        return const <fx.TreeNode>[];
      }
      rethrow;
    }
    return [
      for (final e in _list(res))
        fx.TreeNode(
          path: '${e['path']}',
          name: '${e['name']}',
          type: e['type'] == 'directory' ? fx.EntryType.directory : fx.EntryType.file,
          depth: childDepth,
          isSymbolicLink: e['isSymbolicLink'] == true,
        ),
    ];
  }

  @override
  Future<fx.GitSnapshot> gitStatus() async {
    final summary = _map(await rpc('host/git/getRepositorySummary', {'workspacePath': workspacePath}));
    final ok = summary['isGitAvailable'] == true && summary['isRepository'] == true;
    if (!ok) return const fx.GitSnapshot(available: false);
    final rows = [
      ..._list(await rpc('host/git/getChanges', {'workspacePath': workspacePath, 'sourceId': 'unstaged'})),
      ..._list(await rpc('host/git/getChanges', {'workspacePath': workspacePath, 'sourceId': 'staged'})),
    ];
    return fx.GitSnapshot(available: true, changes: [
      for (final c in rows)
        fx.GitChange(
          path: '${c['path']}',
          kind: switch ('${c['kind']}') {
            'added' => fx.GitStatus.added,
            'deleted' => fx.GitStatus.deleted,
            'renamed' => fx.GitStatus.renamed,
            _ => fx.GitStatus.modified,
          },
          isUntracked: c['isUntracked'] == true,
          section: c['section'] as String?,
        ),
    ]);
  }
}

// ---------------------------------------------------------------- git

GitHeadRefType _head(Object? v) => v == 'detached' ? GitHeadRefType.detached : GitHeadRefType.branch;

GitRepositorySummary summaryFromJson(Object? o) {
  final j = _map(o);
  return GitRepositorySummary(
    workspacePath: '${j['workspacePath'] ?? ''}',
    repoRoot: '${j['repoRoot'] ?? ''}',
    workspaceInRepoPath: '${j['workspaceInRepoPath'] ?? '.'}',
    branchName: j['branchName'] as String?,
    trackingBranchName: j['trackingBranchName'] as String?,
    headRefType: _head(j['headRefType']),
    ahead: (j['ahead'] as num?)?.toInt() ?? 0,
    behind: (j['behind'] as num?)?.toInt() ?? 0,
    isDirty: j['isDirty'] == true,
    isGitAvailable: j['isGitAvailable'] != false,
    isRepository: j['isRepository'] != false,
  );
}

GitFileChange fileChangeFromJson(Map<String, dynamic> j) => GitFileChange(
      path: '${j['path']}',
      repoRelativePath: '${j['repoRelativePath'] ?? j['path']}',
      workspaceRelativePath: '${j['workspaceRelativePath'] ?? j['path']}',
      kind: switch ('${j['kind']}') {
        'added' => GitChangeKind.added,
        'deleted' => GitChangeKind.deleted,
        'renamed' => GitChangeKind.renamed,
        _ => GitChangeKind.modified,
      },
      section: switch ('${j['section']}') {
        'staged' => GitChangeSectionId.staged,
        'untracked' => GitChangeSectionId.untracked,
        'conflicted' => GitChangeSectionId.conflicted,
        'branch' => GitChangeSectionId.branch,
        'lastTurn' => GitChangeSectionId.lastTurn,
        _ => GitChangeSectionId.unstaged,
      },
      added: (j['added'] as num?)?.toInt() ?? 0,
      removed: (j['removed'] as num?)?.toInt() ?? 0,
      isStaged: j['isStaged'] == true,
      isUntracked: j['isUntracked'] == true,
      isConflicted: j['isConflicted'] == true,
    );

List<GitFileChange> _changes(Object? o) => [for (final c in _list(o)) fileChangeFromJson(c)];

GitBranchMutationIssueCode _issueCode(String c) => switch (c) {
      'invalid-branch-name' => GitBranchMutationIssueCode.invalidBranchName,
      'branch-already-exists' => GitBranchMutationIssueCode.branchAlreadyExists,
      'target-branch-not-found' => GitBranchMutationIssueCode.targetBranchNotFound,
      'tracked-changes-would-be-overwritten' =>
        GitBranchMutationIssueCode.trackedChangesWouldBeOverwritten,
      'untracked-changes-would-be-overwritten' =>
        GitBranchMutationIssueCode.untrackedChangesWouldBeOverwritten,
      'conflicts-present' => GitBranchMutationIssueCode.conflictsPresent,
      'operation-in-progress' => GitBranchMutationIssueCode.operationInProgress,
      'branch-in-other-worktree' => GitBranchMutationIssueCode.branchInOtherWorktree,
      _ => GitBranchMutationIssueCode.unknown,
    };

GitBranchMutationResult _mutation(Object? o) {
  final j = _map(o);
  return GitBranchMutationResult(
    ok: j['ok'] == true,
    action: j['action'] == 'create-and-switch'
        ? GitBranchMutationAction.createAndSwitch
        : GitBranchMutationAction.switchBranch,
    branchName: j['branchName'] as String?,
    didChange: j['didChange'] == true,
    created: j['created'] == true,
    summary: summaryFromJson(j['summary']),
    issues: [
      for (final i in _list(j['issues']))
        GitBranchMutationIssue(
          code: _issueCode('${i['code']}'),
          message: '${i['message'] ?? ''}',
          paths: [for (final p in (i['paths'] as List? ?? const [])) '$p'],
          detail: i['detail'] as String?,
        ),
    ],
  );
}

/// `git` channel adapter for the reev_git UI.
class RpcGitService implements GitService {
  RpcGitService(this.rpc);
  final HostRpc rpc;

  Future<Object?> _c(String cmd, Map<String, dynamic> p) => rpc('host/git/$cmd', p);

  @override
  Future<GitRefreshResult> refresh(String workspacePath,
      {bool includeIdentity = false, bool includeBranchComparison = false}) async {
    final j = _map(await _c('refresh', {
      'workspacePath': workspacePath,
      'includeIdentity': includeIdentity,
      'includeBranchComparison': includeBranchComparison,
    }));
    final cmp = j['branchComparison'];
    return GitRefreshResult(
      summary: summaryFromJson(j['summary']),
      identity: j['identity'] is Map ? _identity(j['identity']) : null,
      unstagedChanges: _changes(j['unstagedChanges']),
      stagedChanges: _changes(j['stagedChanges']),
      branchComparison: cmp is Map
          ? GitBranchComparison(
              baseRef: cmp['baseRef'] as String?,
              headRef: cmp['headRef'] as String?,
              comparisonLabel: cmp['comparisonLabel'] as String?,
              changes: _changes(cmp['changes']),
            )
          : null,
    );
  }

  GitIdentity _identity(Object? o) {
    final j = _map(o);
    return GitIdentity(userName: j['userName'] as String?, userEmail: j['userEmail'] as String?);
  }

  @override
  Future<List<GitFileChange>> getChanges(String workspacePath, GitChangeSourceId sourceId) async =>
      _changes(await _c('getChanges', {'workspacePath': workspacePath, 'sourceId': sourceId.name}));

  @override
  Future<GitDiffResult> getDiff(String workspacePath, String path, GitChangeSourceId sourceId) async {
    final j = _map(await _c('getDiff', {'workspacePath': workspacePath, 'path': path, 'sourceId': sourceId.name}));
    return GitDiffResult(
      path: '${j['path'] ?? path}',
      availability: switch ('${j['availability']}') {
        'patch' => GitDiffAvailability.patch,
        'binary' => GitDiffAvailability.binary,
        'truncated' => GitDiffAvailability.truncated,
        _ => GitDiffAvailability.unavailable,
      },
      patch: j['patch'] as String?,
      beforeContent: j['beforeContent'] as String?,
      afterContent: j['afterContent'] as String?,
      summary: j['summary'] as String?,
    );
  }

  @override
  Future<GitIdentity> getIdentity(String workspacePath) async =>
      _identity(await _c('getIdentity', {'workspacePath': workspacePath}));

  @override
  Future<GitLocalBranchListResult> getLocalBranches(String workspacePath) async {
    final j = _map(await _c('getLocalBranches', {'workspacePath': workspacePath}));
    return GitLocalBranchListResult(
      headRefType: _head(j['headRefType']),
      currentBranchName: j['currentBranchName'] as String?,
      branches: [
        for (final b in _list(j['branches']))
          GitLocalBranch(
            name: '${b['name']}',
            isCurrent: b['isCurrent'] == true,
            upstreamName: b['upstreamName'] as String?,
            commitHash: b['commitHash'] as String?,
            commitTimestampMs: (b['commitTimestampMs'] as num?)?.toInt(),
          ),
      ],
    );
  }

  @override
  Future<GitBranchMutationResult> switchBranch(String workspacePath, String targetBranchName) async =>
      _mutation(await _c('switchBranch', {'workspacePath': workspacePath, 'targetBranchName': targetBranchName}));

  @override
  Future<GitBranchMutationResult> createBranchAndSwitch(String workspacePath, String branchName) async =>
      _mutation(await _c('createBranchAndSwitch', {'workspacePath': workspacePath, 'branchName': branchName}));

  @override
  Future<void> stagePaths(String workspacePath, List<String> paths) async {
    await _c('stagePaths', {'workspacePath': workspacePath, 'paths': paths});
  }

  @override
  Future<GitCommitResult> commit(String workspacePath,
      {required String message, List<String>? paths, bool stagedOnly = false}) async {
    final j = _map(await _c('commit', {
      'workspacePath': workspacePath,
      'message': message,
      'paths': ?paths,
      'stagedOnly': stagedOnly,
    }));
    return GitCommitResult(commitHash: '${j['commitHash'] ?? ''}', summary: summaryFromJson(j['summary']));
  }

  @override
  Future<GitGeneratedCommitMessage> generateCommitMessage(String workspacePath,
      {String? workspaceIdentity,
      String? locale,
      bool includeUnstaged = true,
      List<String>? currentSessionFilePaths,
      GitCommitMessageConversationContext? conversationContext}) {
    // The hub port returns "not available" (the original shells to the agent
    // layer), so surface that as an error the dialog already handles.
    throw UnsupportedError('generateCommitMessage is not available on the hub');
  }

  @override
  Future<GitPushResult> push(String workspacePath) async {
    final j = _map(await _c('push', {'workspacePath': workspacePath}));
    return GitPushResult(
      branchName: j['branchName'] as String?,
      trackingBranchName: j['trackingBranchName'] as String?,
      remoteName: j['remoteName'] as String?,
      setUpstream: j['setUpstream'] == true,
    );
  }

  @override
  Future<GitCommitGraphResult> getCommitGraph(String workspacePath, {int maxCount = 50, int skip = 0}) async {
    final j = _map(await _c('getCommitGraph', {'workspacePath': workspacePath, 'maxCount': maxCount, 'skip': skip}));
    return GitCommitGraphResult(
      hasMore: j['hasMore'] == true,
      commits: [
        for (final c in _list(j['commits']))
          GitCommitGraphCommit(
            hash: '${c['hash']}',
            parents: [for (final p in (c['parents'] as List? ?? const [])) '$p'],
            refs: [
              for (final r in _list(c['refs']))
                GitCommitGraphRef('${r['name']}', switch ('${r['kind']}') {
                  'remote' => GitCommitGraphRefKind.remote,
                  'tag' => GitCommitGraphRefKind.tag,
                  'head' => GitCommitGraphRefKind.head,
                  _ => GitCommitGraphRefKind.branch,
                }),
            ],
            subject: '${c['subject'] ?? ''}',
            authorName: c['authorName'] as String?,
            authoredAtMs: (c['authoredAtMs'] as num?)?.toInt(),
          ),
      ],
    );
  }
}

/// DirectoryBrowser backend over host/file/readdir + host/system/info.
class RpcDirectoryService implements fx.DirectoryService {
  RpcDirectoryService(this.rpc);
  final HostRpc rpc;

  @override
  Future<String> homeDir() async =>
      '${_map(await rpc('host/system/info', const {}))['homedir'] ?? '/'}';

  @override
  Future<List<fx.DirEntry>> readDirectory(String path,
      {bool includeHidden = false}) async {
    final res = await rpc(
        'host/file/readdir', {'path': path, if (includeHidden) 'includeHidden': true});
    return fx.filterDirectoryBrowserEntries([
      for (final e in _list(res))
        fx.DirEntry(
          path: '${e['path']}',
          name: '${e['name']}',
          type: e['type'] == 'directory' ? fx.EntryType.directory : fx.EntryType.file,
          isSymbolicLink: e['isSymbolicLink'] == true,
        ),
    ]);
  }
}
