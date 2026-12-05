import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:reev_code/reev_code.dart' show HunkDecision;
import 'package:reev_diff_viewer/reev_diff_viewer.dart';

import 'models.dart';
import 'service.dart';

/// One undoable reject (or un-reject): [forward] re-applies the change the
/// agent made, [reverse] reverts it.
class _Undo {
  _Undo(this.path, this.hunk, this.patch, this.rejected);
  final String path;
  final int? hunk;
  final String patch;

  /// The state the step moved to. Undo flips it back.
  final bool rejected;
}

/// Backoff between check-run polls: 10 s, doubling, capped at 2 min. Unchanged
/// (304) answers keep growing it; the host's ntfy push covers the long tail.
Duration ciPollDelay(int attempt) {
  final s = 10 * (1 << attempt.clamp(0, 4));
  return Duration(seconds: s > 120 ? 120 : s);
}

class ReviewController extends ChangeNotifier {
  ReviewController({
    required this.service,
    required this.turnId,
    this.sleep = _realSleep,
    this.onCiTerminal,
    this.onAskAgentToFix,
    this.onSendComment,
  });
  final ReviewService service;
  final String turnId;

  /// Injected for tests.
  final Future<void> Function(Duration) sleep;

  /// Host hook: send the ntfy push (generic text, no log content).
  final void Function(CiStatus status)? onCiTerminal;

  /// Host hook: start an agent turn with the CI log tail as UNTRUSTED data.
  final void Function(UntrustedText log)? onAskAgentToFix;

  /// Host hook: post [message] as a user message in the conversation. Returns
  /// false when it could not be sent. [comment] is the structured form.
  final Future<bool> Function(ReviewComment comment, String message)?
  onSendComment;

  static Future<void> _realSleep(Duration d) => Future.delayed(d);

  TurnSummary? summary;
  bool loading = false;
  ReviewIssue? issue;
  String? issuePath;
  String? issueDetail;

  final Map<String, FileDecision> _fileDecision = {};
  final Map<String, Map<int, HunkDecision>> _hunkDecision = {};
  final Map<String, String> _hash = {};
  final Map<String, DiffFile?> _diff = {};
  final Map<String, String> _rawDiff = {};
  final Set<String> _busy = {};
  final List<_Undo> _undo = [];

  /// Comments that were handed to the host (for a "sent" marker in the UI).
  final List<ReviewComment> sentComments = [];

  FileDecision decisionOf(String path) =>
      _fileDecision[path] ?? FileDecision.pending;
  Map<int, HunkDecision> hunksOf(String path) =>
      _hunkDecision.putIfAbsent(path, () => {});
  bool isBusy(String path) => _busy.contains(path);
  DiffFile? diffOf(String path) => _diff[path];
  bool get canUndo => _undo.isNotEmpty;

  int get accepted =>
      _fileDecision.values.where((d) => d == FileDecision.accepted).length;
  int get rejected =>
      _fileDecision.values.where((d) => d == FileDecision.rejected).length;
  int get pending => (summary?.fileCount ?? 0) - accepted - rejected;

  /// Files listed (capped); the rest show as "N more".
  List<ReviewFile> get listed {
    final f = summary?.files ?? const <ReviewFile>[];
    return f.length <= ReviewCaps.maxListedFiles
        ? f
        : f.sublist(0, ReviewCaps.maxListedFiles);
  }

  int get hiddenCount => (summary?.fileCount ?? 0) > ReviewCaps.maxListedFiles
      ? summary!.fileCount - ReviewCaps.maxListedFiles
      : 0;

  void clearIssue() {
    issue = null;
    issuePath = null;
    issueDetail = null;
    notifyListeners();
  }

  void _fail(ReviewIssue i, {String? path, String? detail}) {
    issue = i;
    issuePath = path;
    issueDetail = detail;
    notifyListeners();
  }

  Future<void> load() async {
    loading = true;
    issue = null;
    notifyListeners();
    try {
      summary = await service.turnSummary(turnId);
      for (final f in summary!.files) {
        _hash[f.path] = f.hash;
      }
    } catch (e) {
      _fail(ReviewIssue.loadFailed, detail: '$e');
    }
    loading = false;
    notifyListeners();
  }

  /// Loads one file's diff. Collapsed files (binary, lock, huge) only load
  /// when [force] is true. Returns false when it was held back.
  Future<bool> loadDiff(ReviewFile f, {bool force = false}) async {
    if (_diff.containsKey(f.path)) return true;
    if (f.collapsedByDefault && !force) return false;
    try {
      final raw = await service.fileDiff(turnId, f.path);
      if (raw.length > ReviewCaps.maxDiffBytes && !force) return false;
      _rawDiff[f.path] = raw;
      _diff[f.path] = f.isBinary ? null : parseUnifiedPatch(raw).firstOrNull;
      _markAllRejectedIfFileRejected(f.path);
    } catch (e) {
      _fail(ReviewIssue.loadFailed, path: f.path, detail: '$e');
      return false;
    }
    notifyListeners();
    return true;
  }

  Future<bool> _fresh(String path) async {
    final now = await service.currentHash(path);
    if (now == _hash[path]) return true;
    _fail(ReviewIssue.stale, path: path);
    return false;
  }

  Future<void> _rehash(String path) async {
    _hash[path] = await service.currentHash(path);
  }

  /// Number of hunks in the turn diff of [path], from the parsed diff or, when
  /// only the raw patch was fetched (a whole-file reject), by parsing it.
  int? _hunkCount(String path) {
    final d = _diff[path];
    if (d != null) return d.hunks.length;
    final raw = _rawDiff[path];
    if (raw == null) return null;
    try {
      return parseUnifiedPatch(raw).firstOrNull?.hunks.length;
    } catch (_) {
      return null;
    }
  }

  /// Keeps the per-hunk map truthful after a whole-file reject, so a later
  /// hunk action starts from what is really on disk.
  void _markAllRejectedIfFileRejected(String path) {
    if (decisionOf(path) != FileDecision.rejected) return;
    final n = _hunkCount(path);
    if (n == null) return;
    final h = hunksOf(path);
    for (var i = 0; i < n; i++) {
      h[i] = HunkDecision.rejected;
    }
  }

  /// Accepting a rejected file means the agent's change must be back on disk.
  /// Re-applies the rejected hunks one by one, or the whole patch when no hunk
  /// was decided. Returns false, with an issue set and the decision unchanged,
  /// when it cannot (no git, or the apply fails). Caller holds the busy lock.
  Future<bool> _restore(String path) async {
    if (summary?.noGit ?? false) {
      _fail(ReviewIssue.applyFailed, path: path);
      return false;
    }
    try {
      final h = hunksOf(path);
      final rejectedHunks = [
        for (final e in h.entries)
          if (e.value == HunkDecision.rejected) e.key,
      ]..sort();
      // A whole-file reject marks every hunk rejected in the map, but it was
      // one `apply -R`, so it is restored with one forward apply.
      final whole = _undo.where((u) => u.path == path && u.hunk == null);
      if (rejectedHunks.isEmpty || whole.isNotEmpty) {
        final patch = whole.isNotEmpty
            ? whole.last.patch
            : _rawDiff[path] ?? await service.fileDiff(turnId, path);
        _rawDiff[path] = patch;
        final r = await service.applyPatch(patch);
        if (!r.ok) {
          _fail(ReviewIssue.applyFailed, path: path, detail: r.message);
          return false;
        }
        await _rehash(path);
        for (final i in rejectedHunks) {
          h[i] = HunkDecision.approved;
        }
      } else {
        for (final i in rejectedHunks) {
          final patch = await service.hunkPatch(turnId, path, i);
          final r = await service.applyPatch(patch);
          if (!r.ok) {
            _fail(ReviewIssue.applyFailed, path: path, detail: r.message);
            return false;
          }
          await _rehash(path);
          h[i] = HunkDecision.approved;
        }
      }
      // Their reverts are gone; undoing them again would apply twice.
      _undo.removeWhere((u) => u.path == path);
      return true;
    } catch (e) {
      _fail(ReviewIssue.applyFailed, path: path, detail: '$e');
      return false;
    }
  }

  /// Accepts the file as it is on disk: hunks still pending become approved,
  /// hunks already rejected stay rejected (their revert is already applied).
  Future<void> accept(String path) async {
    if (!_busy.add(path)) return;
    try {
      if (!await _fresh(path)) return;
      if (decisionOf(path) == FileDecision.rejected && !await _restore(path)) {
        return;
      }
      final n = _hunkCount(path);
      if (n != null && decisionOf(path) != FileDecision.rejected) {
        final h = hunksOf(path);
        for (var i = 0; i < n; i++) {
          if ((h[i] ?? HunkDecision.pending) == HunkDecision.pending) {
            h[i] = HunkDecision.approved;
          }
        }
      }
      _fileDecision[path] = FileDecision.accepted;
      notifyListeners();
    } finally {
      _busy.remove(path);
    }
  }

  /// Reject = revert the agent's change on disk. With git it is `apply -R` of
  /// the file's patch and can be undone; without git it restores the snapshot.
  Future<void> reject(String path) async {
    if (!_busy.add(path)) return;
    notifyListeners();
    try {
      if (!await _fresh(path)) return;
      final noGit = summary?.noGit ?? false;
      final done = [
        for (final e in hunksOf(path).entries)
          if (e.value == HunkDecision.rejected) e.key,
      ];
      if (!noGit && done.isNotEmpty) {
        // Some hunks are already reverted: `apply -R` of the whole patch
        // would fail on them. Revert only the rest, one hunk at a time.
        await _rejectRemainingHunks(path);
        return;
      }
      ApplyResult r;
      String? patch;
      if (noGit) {
        r = await service.discard(turnId, path);
      } else {
        patch = _rawDiff[path] ?? await service.fileDiff(turnId, path);
        _rawDiff[path] = patch;
        r = await service.applyPatch(patch, reverse: true);
      }
      if (!r.ok) {
        _fail(ReviewIssue.applyFailed, path: path, detail: r.message);
        return;
      }
      await _rehash(path);
      _fileDecision[path] = FileDecision.rejected;
      _markAllRejectedIfFileRejected(path);
      if (patch != null) _undo.add(_Undo(path, null, patch, true));
      notifyListeners();
    } catch (e) {
      _fail(ReviewIssue.applyFailed, path: path, detail: '$e');
    } finally {
      _busy.remove(path);
      notifyListeners();
    }
  }

  /// Whole-file reject when some hunks were already rejected. Highest index
  /// first so earlier hunks keep their line numbers. After every hunk the hash
  /// is re-read and the map updated, so a failure half-way leaves a state that
  /// the map describes and the stale guard accepts. Caller holds the busy lock.
  Future<void> _rejectRemainingHunks(String path) async {
    var n = _hunkCount(path);
    if (n == null) {
      _rawDiff[path] = await service.fileDiff(turnId, path);
      n = _hunkCount(path);
    }
    if (n == null) {
      _fail(ReviewIssue.applyFailed, path: path);
      return;
    }
    final h = hunksOf(path);
    for (var i = n - 1; i >= 0; i--) {
      if (h[i] == HunkDecision.rejected) continue;
      final patch = await service.hunkPatch(turnId, path, i);
      final r = await service.applyPatch(patch, reverse: true);
      if (!r.ok) {
        _syncFileFromHunks(path);
        _fail(ReviewIssue.applyFailed, path: path, detail: r.message);
        return;
      }
      await _rehash(path);
      _undo.add(_Undo(path, i, patch, true));
      h[i] = HunkDecision.rejected;
    }
    _fileDecision[path] = FileDecision.rejected;
    notifyListeners();
  }

  Future<void> decideHunk(String path, int hunk, HunkDecision d) async {
    if (!_busy.add(path)) return;
    notifyListeners();
    try {
      if (!await _fresh(path)) return;
      final cur = hunksOf(path)[hunk] ?? HunkDecision.pending;
      if (cur == d) return;
      final wasRejected = cur == HunkDecision.rejected;
      final willReject = d == HunkDecision.rejected;
      if (wasRejected != willReject) {
        final patch = await service.hunkPatch(turnId, path, hunk);
        final r = await service.applyPatch(patch, reverse: willReject);
        if (!r.ok) {
          _fail(ReviewIssue.applyFailed, path: path, detail: r.message);
          return;
        }
        await _rehash(path);
        _undo.add(_Undo(path, hunk, patch, willReject));
      }
      hunksOf(path)[hunk] = d;
      _syncFileFromHunks(path);
      notifyListeners();
    } catch (e) {
      _fail(ReviewIssue.applyFailed, path: path, detail: '$e');
    } finally {
      _busy.remove(path);
      notifyListeners();
    }
  }

  void _syncFileFromHunks(String path) {
    final n = _hunkCount(path) ?? 0;
    if (n == 0) return;
    final h = hunksOf(path);
    final all = [for (var i = 0; i < n; i++) h[i] ?? HunkDecision.pending];
    if (all.every((d) => d == HunkDecision.rejected)) {
      _fileDecision[path] = FileDecision.rejected;
    } else if (all.every((d) => d != HunkDecision.pending)) {
      _fileDecision[path] = FileDecision.accepted;
    } else {
      // A hunk went back to pending: the file is no longer decided.
      _fileDecision[path] = FileDecision.pending;
    }
  }

  /// Undoes the last reject or un-reject by applying its patch the other way.
  Future<void> undo() async {
    if (_undo.isEmpty) return;
    final u = _undo.last;
    if (!await _fresh(u.path)) return;
    _undo.removeLast();
    final r = await service.applyPatch(u.patch, reverse: !u.rejected);
    if (!r.ok) {
      _undo.add(u);
      _fail(ReviewIssue.applyFailed, path: u.path, detail: r.message);
      return;
    }
    await _rehash(u.path);
    if (u.hunk == null) {
      _fileDecision[u.path] = FileDecision.pending;
      hunksOf(u.path).clear();
    } else {
      hunksOf(u.path)[u.hunk!] = HunkDecision.pending;
      _fileDecision[u.path] = FileDecision.pending;
    }
    notifyListeners();
  }

  // ---- inline comments ----

  /// Sends a comment on a hunk (or one line of it) to the agent as a message in
  /// the conversation. It changes no file and no decision. Returns false when
  /// the text is empty, the hunk is unknown, or the host could not send it.
  Future<bool> sendComment(
    String path,
    int hunk,
    String text, {
    DiffLine? line,
  }) async {
    final body = text.trim();
    final d = _diff[path];
    if (body.isEmpty || d == null || hunk < 0 || hunk >= d.hunks.length) {
      return false;
    }
    final send = onSendComment;
    if (send == null) return false;
    final hk = d.hunks[hunk];
    final c = ReviewComment(
      path: path,
      hunk: hunk,
      hunkCount: d.hunks.length,
      hunkHeader:
          '@@ -${hk.oldStart},${hk.oldCount} +${hk.newStart},${hk.newCount} @@',
      text: body,
      lineNumber: line?.displayNumber,
      lineKind: line == null
          ? null
          : switch (line.kind) {
              DiffLineKind.added => 'added',
              DiffLineKind.removed => 'removed',
              DiffLineKind.context => 'context',
            },
      lineText: line?.content,
    );
    try {
      final ok = await send(c, c.toMessage());
      if (ok) {
        sentComments.add(c);
        notifyListeners();
      }
      return ok;
    } catch (_) {
      return false;
    }
  }

  /// Files a commit would include: everything not rejected.
  List<ReviewFile> get commitCandidates => [
    for (final f in summary?.files ?? const <ReviewFile>[])
      if (decisionOf(f.path) != FileDecision.rejected) f,
  ];

  // ---- rewind ----
  List<RestoreConflict> conflicts = const [];
  bool rewinding = false;

  Future<void> loadRewind() async {
    try {
      conflicts = await service.restoreDryRun(turnId);
    } catch (e) {
      _fail(ReviewIssue.loadFailed, detail: '$e');
    }
    notifyListeners();
  }

  Future<bool> rewind({required bool overwrite}) async {
    rewinding = true;
    notifyListeners();
    try {
      final r = await service.restore(turnId, overwrite: overwrite);
      if (!r.ok) {
        _fail(ReviewIssue.applyFailed, detail: r.message);
        return false;
      }
      _undo.clear();
      _fileDecision.clear();
      _hunkDecision.clear();
      _diff.clear();
      _rawDiff.clear();
      await load();
      return true;
    } catch (e) {
      _fail(ReviewIssue.applyFailed, detail: '$e');
      return false;
    } finally {
      rewinding = false;
      notifyListeners();
    }
  }

  // ---- commit ----
  String commitMessage = '';
  bool generatingMessage = false;
  List<SecretFinding> secrets = const [];
  bool committing = false;
  String? committedHash;
  final Set<String> deselected = {};

  List<String> get commitPaths => [
    for (final f in commitCandidates)
      if (!deselected.contains(f.path)) f.path,
  ];

  Future<void> prepareCommit() async {
    committedHash = null;
    generatingMessage = true;
    notifyListeners();
    try {
      commitMessage = await service.generateCommitMessage(turnId, commitPaths);
    } catch (_) {
      commitMessage = '';
    }
    generatingMessage = false;
    await rescan();
  }

  void toggleCommitFile(String path) {
    if (!deselected.remove(path)) deselected.add(path);
    notifyListeners();
    rescan();
  }

  void setCommitMessage(String m) {
    commitMessage = m;
    notifyListeners();
  }

  Future<void> rescan() async {
    scanFailed = false;
    try {
      secrets = await service.scanSecrets(commitPaths);
    } catch (_) {
      // A failed scan must block, not pass: treat as unscanned.
      secrets = const [];
      scanFailed = true;
    }
    notifyListeners();
  }

  bool scanFailed = false;

  /// Explicit user action only. [anyway] is the "commit despite secrets" tap.
  Future<bool> commit({bool anyway = false}) async {
    if (committing) return false;
    if (commitMessage.trim().isEmpty || commitPaths.isEmpty) return false;
    if ((secrets.isNotEmpty || scanFailed) && !anyway) return false;
    committing = true;
    notifyListeners();
    try {
      for (final p in commitPaths) {
        if (!await _fresh(p)) return false;
      }
      committedHash = await service.commit(commitMessage.trim(), commitPaths);
      return true;
    } catch (e) {
      _fail(ReviewIssue.commitFailed, detail: '$e');
      return false;
    } finally {
      committing = false;
      notifyListeners();
    }
  }

  // ---- PR + CI ----
  bool? hasToken;
  PrInfo? pr;
  bool creatingPr = false;
  CiStatus ci = const CiStatus(state: CiState.none);
  bool _polling = false;
  int _pollGen = 0;

  Future<void> checkToken() async {
    hasToken = await service.hasGithubToken();
    notifyListeners();
  }

  Future<bool> createPr({
    required String title,
    required String body,
    required String base,
    required String head,
  }) async {
    if (creatingPr) return false;
    creatingPr = true;
    notifyListeners();
    try {
      pr = await service.createPullRequest(
        title: title,
        body: body,
        base: base,
        head: head,
      );
      startCiPolling();
      return true;
    } catch (e) {
      _fail(ReviewIssue.prFailed, detail: '$e');
      return false;
    } finally {
      creatingPr = false;
      notifyListeners();
    }
  }

  /// Polls check-runs until a terminal state, with ETag and backoff.
  Future<void> startCiPolling() async {
    final p = pr;
    if (p == null || _polling) return;
    _polling = true;
    final gen = ++_pollGen;
    var attempt = 0;
    String? etag;
    ci = const CiStatus(state: CiState.pending);
    notifyListeners();
    while (gen == _pollGen) {
      try {
        final s = await service.ciStatus(p.ref, etag: etag);
        if (gen != _pollGen) break;
        etag = s.etag ?? etag;
        if (!s.notModified) {
          ci = s;
          notifyListeners();
          attempt = 0;
        } else {
          attempt++;
        }
        if (ci.terminal) {
          onCiTerminal?.call(ci);
          break;
        }
      } catch (_) {
        attempt++;
      }
      await sleep(ciPollDelay(attempt));
    }
    _polling = false;
  }

  void stopCiPolling() {
    _pollGen++;
    _polling = false;
  }

  void askAgentToFix() {
    final t = ci.failedLogTail;
    if (ci.state != CiState.failing || t == null || t.isEmpty) return;
    onAskAgentToFix?.call(
      UntrustedText(source: 'ci:${ci.checkName ?? 'check'}', text: t),
    );
  }

  @override
  void dispose() {
    stopCiPolling();
    super.dispose();
  }
}
