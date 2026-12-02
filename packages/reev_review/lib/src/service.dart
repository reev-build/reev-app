import 'models.dart';

/// Everything the review UI needs from the hub. All calls are mocked in tests.
/// Shapes follow the plan: hunkPatch / applyPatch / discard, restore dry_run,
/// GitHub REST through the vault token, check-runs with ETag.
abstract interface class ReviewService {
  /// Turn summary from the turn-start snapshot diff (plus shell changes).
  Future<TurnSummary> turnSummary(String turnId);

  /// Unified diff of one file for the turn. Loaded lazily per file.
  Future<String> fileDiff(String turnId, String path);

  /// Hash of the file on disk now (stale check).
  Future<String> currentHash(String path);

  /// Patch for one hunk of the turn diff (0-based index).
  Future<String> hunkPatch(String turnId, String path, int hunk);

  /// `git apply` (or the snapshot equivalent). [reverse] is `-R`, [cached] is
  /// `--cached`, [dryRun] is `--check`.
  Future<ApplyResult> applyPatch(
    String patch, {
    bool reverse = false,
    bool cached = false,
    bool dryRun = false,
  });

  /// Restore one file to its pre-turn state (used when there is no git).
  Future<ApplyResult> discard(String turnId, String path);

  /// Files a rewind to before the turn would clobber (changed since).
  Future<List<RestoreConflict>> restoreDryRun(String turnId);

  /// Rewind to before the turn. Conflicted paths are skipped unless
  /// [overwrite] is true.
  Future<ApplyResult> restore(String turnId, {bool overwrite = false});

  Future<String> generateCommitMessage(String turnId, List<String> paths);

  /// Secret scan of the staged diff for [paths].
  Future<List<SecretFinding>> scanSecrets(List<String> paths);

  /// Creates a local commit. Returns the hash. Never pushes.
  Future<String> commit(String message, List<String> paths);

  Future<bool> hasGithubToken();
  Future<PrInfo> createPullRequest({
    required String title,
    required String body,
    required String base,
    required String head,
  });

  /// Check-runs for [ref]. Pass the previous etag; a 304 comes back with
  /// `notModified: true`.
  Future<CiStatus> ciStatus(String ref, {String? etag});
}
