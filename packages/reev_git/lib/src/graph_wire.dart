import 'conflict.dart' show GitChannelCall;
import 'models.dart';

/// A cursor the backend accepts: 4-64 hex chars.
bool isValidGitCursor(String? h) =>
    h != null && RegExp(r'^[0-9a-fA-F]{4,64}$').hasMatch(h);

/// Backend cap for `getCommitGraph` `maxCount` (git.rs MAX_GIT_GRAPH_MAX_COUNT).
const int gitGraphWireMaxCount = 200;

GitCommitGraphRefKind _kind(Object? k) => switch (k) {
  'tag' => GitCommitGraphRefKind.tag,
  'remote' => GitCommitGraphRefKind.remote,
  'head' => GitCommitGraphRefKind.head,
  _ => GitCommitGraphRefKind.branch,
};

/// Decodes the `getCommitGraph` result:
/// `{commits:[{hash,parents[],refs[{name,kind}],subject,authorName?,authoredAtMs?}],hasMore}`.
/// Kinds are head | branch | remote | tag. Unknown kinds read as branch.
GitCommitGraphResult parseGitCommitGraph(Object? raw) {
  final m = raw is Map ? raw : const {};
  final commits = <GitCommitGraphCommit>[];
  for (final c in (m['commits'] as List? ?? const [])) {
    if (c is! Map || c['hash'] is! String) continue;
    commits.add(
      GitCommitGraphCommit(
        hash: c['hash'] as String,
        parents: [for (final p in (c['parents'] as List? ?? const [])) '$p'],
        refs: [
          for (final r in (c['refs'] as List? ?? const []))
            if (r is Map && r['name'] is String)
              GitCommitGraphRef(r['name'] as String, _kind(r['kind'])),
        ],
        subject: (c['subject'] as String?) ?? '',
        authorName: c['authorName'] as String?,
        authoredAtMs: (c['authoredAtMs'] as num?)?.toInt(),
      ),
    );
  }
  return GitCommitGraphResult(commits: commits, hasMore: m['hasMore'] == true);
}

/// One `getCommitGraph` call over the git channel. `maxCount` is clamped to
/// the backend cap; the server answers `hasMore` by reading one extra commit.
///
/// With [afterHash] the server seeds the walk at that commit, skips it, and
/// pages OLDER (no `skip` is sent). It is exact for a linear or main lane. From
/// a side-lane cursor, interleaved commits of other lanes below it may not be
/// listed again, so exhaustive multi-ref paging uses `skip`. An unknown hash
/// fails with `fault.git.failed`.
Future<GitCommitGraphResult> getCommitGraphViaChannel(
  GitChannelCall call,
  String workspacePath, {
  int maxCount = 50,
  int skip = 0,
  String? afterHash,
}) async {
  final raw = await call('getCommitGraph', {
    'workspacePath': workspacePath,
    'maxCount': maxCount.clamp(1, gitGraphWireMaxCount),
    if (isValidGitCursor(afterHash))
      'afterHash': afterHash!
    else
      'skip': skip < 0 ? 0 : skip,
  });
  return parseGitCommitGraph(raw);
}

/// Optional capability of a [GitService]: page by cursor. The graph controller
/// uses it only when `GitGraphController.useCursor` is true.
abstract interface class GitGraphCursorService {
  Future<GitCommitGraphResult> getCommitGraphAfter(
    String workspacePath, {
    required String afterHash,
    int maxCount = 50,
  });
}
