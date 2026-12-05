import 'package:reev_review/reev_review.dart';

const patchA = '''diff --git a/lib/a.dart b/lib/a.dart
--- a/lib/a.dart
+++ b/lib/a.dart
@@ -1,3 +1,3 @@
 l1
-old
+new
 l3
@@ -20,3 +20,4 @@
 m1
+added
 m2
 m3
''';

class FakeReview implements ReviewService {
  final calls = <String>[];
  final disk = <String, String>{
    'lib/a.dart': 'h1',
    'lib/b.dart': 'h2',
    'pubspec.lock': 'h3',
  };
  bool noGit = false;
  bool applyOk = true;

  /// Patches (as passed to applyPatch) that fail to apply.
  final failPatches = <String>{};
  List<RestoreConflict> conflicts = const [];
  List<SecretFinding> secrets = const [];
  bool token = true;
  List<CiStatus> ciQueue = [];
  int ciCalls = 0;

  @override
  Future<TurnSummary> turnSummary(String turnId) async => TurnSummary(
    turnId: turnId,
    noGit: noGit,
    files: [
      const ReviewFile(
        path: 'lib/a.dart',
        kind: ReviewFileKind.modified,
        added: 2,
        removed: 1,
        hash: 'h1',
      ),
      const ReviewFile(
        path: 'lib/b.dart',
        kind: ReviewFileKind.added,
        added: 40,
        removed: 0,
        hash: 'h2',
        source: ReviewChangeSource.bash,
      ),
      const ReviewFile(
        path: 'pubspec.lock',
        kind: ReviewFileKind.modified,
        added: 300,
        removed: 120,
        hash: 'h3',
      ),
    ],
  );
  @override
  Future<String> fileDiff(String turnId, String path) async {
    calls.add('diff:$path');
    return patchA;
  }

  @override
  Future<String> currentHash(String path) async => disk[path] ?? '';
  @override
  Future<String> hunkPatch(String turnId, String path, int hunk) async =>
      'hunk$hunk';
  @override
  Future<ApplyResult> applyPatch(
    String patch, {
    bool reverse = false,
    bool cached = false,
    bool dryRun = false,
  }) async {
    calls.add(
      'apply:${reverse ? 'R:' : ''}${patch.length > 8 ? 'file' : patch}',
    );
    if (!applyOk || failPatches.contains(patch)) {
      return const ApplyResult.failed('does not apply');
    }
    disk['lib/a.dart'] = 'h-${calls.length}';
    return const ApplyResult.ok();
  }

  @override
  Future<ApplyResult> discard(String turnId, String path) async {
    calls.add('discard:$path');
    disk[path] = 'orig';
    return const ApplyResult.ok();
  }

  @override
  Future<List<RestoreConflict>> restoreDryRun(String turnId) async => conflicts;
  @override
  Future<ApplyResult> restore(String turnId, {bool overwrite = false}) async {
    calls.add('restore:$overwrite');
    return const ApplyResult.ok();
  }

  @override
  Future<String> generateCommitMessage(
    String turnId,
    List<String> paths,
  ) async => 'Add feature\n\nBody line';
  @override
  Future<List<SecretFinding>> scanSecrets(List<String> paths) async => secrets;
  @override
  Future<String> commit(String message, List<String> paths) async {
    calls.add('commit:${paths.join(',')}');
    return 'abc1234';
  }

  @override
  Future<bool> hasGithubToken() async => token;
  @override
  Future<PrInfo> createPullRequest({
    required String title,
    required String body,
    required String base,
    required String head,
  }) async {
    calls.add('pr:$title');
    return const PrInfo(
      number: 42,
      url: 'https://github.com/o/r/pull/42',
      ref: 'abc1234',
    );
  }

  @override
  Future<CiStatus> ciStatus(String ref, {String? etag}) async {
    ciCalls++;
    return ciQueue.isEmpty
        ? const CiStatus(state: CiState.pending, notModified: true)
        : ciQueue.removeAt(0);
  }
}
