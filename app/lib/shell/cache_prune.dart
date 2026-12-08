/// Keeping the app cache under a cap, oldest-first.
///
/// storage_usage.dart measures; this prunes. The 6 GB that reached Ahmed's phone
/// is the reason: the cache directory had no bound at all, and the writers into
/// it are the app's own (Flutter temp, staged share imports, media preview temp,
/// the hub's browser-shot fallback), so bounding it is an app-side job.
///
/// Three things are never deleted, and each is a fact about the file rather than
/// a preference:
///   1. a file a message still points at - the user's data that happens to live
///      in the cache directory, not cache;
///   2. anything under files/attachments - staged shares and attachments are
///      the user's files, and deleting one breaks a message that references it;
///   3. anything modified in the last ten minutes - an in-use guard. A download
///      or a screenshot being written right now is a partial file, and deleting
///      it turns a cache trim into a corrupted artifact. Ten minutes is long
///      enough to cover a slow share upload or a big viewport shot and short
///      enough that a runaway writer still gets trimmed inside one session.
///
/// If the cap cannot be reached without breaking one of those three, this deletes
/// nothing further and says so in the result: the storage page reports it, rather
/// than a log line nobody reads.
library;

import 'dart:async';
import 'dart:convert';

import 'package:flutter/foundation.dart' show ValueNotifier, debugPrint;

/// The cap. 256 MB: the cache holds derived bytes only, and every writer into it
/// can regenerate what it lost.
const int cacheCapBytes = 256 * 1024 * 1024;

/// How often the running trim repeats while the app is up. Five minutes is
/// short against the ten-minute in-use guard, so each run can still delete
/// something, and long enough that a directory walk is not itself a cost.
const Duration cacheTrimInterval = Duration(minutes: 5);

/// The running trim: the boot pass, repeated while the app is up.
///
/// The boot pass alone was a bound that fired once per launch, which inside one
/// long session did nothing at all - and a session is exactly when a writer can
/// produce megabytes a second. Same three exclusions, same result object, and
/// every run logged with what it removed and how much, so a number that moves
/// leaves a record instead of an argument.
///
/// This limits the damage and does not stop the writer: if something still
/// writes at 7 MB/s, a working trim means the cache stays bounded and the user
/// loses the last ten minutes of derived output rather than finding gigabytes
/// later. It is not the fix for the 6 GB.
Timer startCacheTrim({
  required CacheRpc rpc,
  required String filesDir,
  required String cacheDir,
  Duration interval = cacheTrimInterval,
  int capBytes = cacheCapBytes,
}) {
  return Timer.periodic(interval, (_) async {
    try {
      final r = await pruneCacheOnBoot(
        rpc: rpc,
        filesDir: filesDir,
        cacheDir: cacheDir,
        capBytes: capBytes,
      );
      if (r == null) {
        debugPrint('REEV cache trim: skipped, attribution unavailable');
        return;
      }
      debugPrint('REEV cache trim: ${r.beforeBytes} -> ${r.afterBytes} bytes, '
          '${r.deletedFiles} files, ${r.freedBytes} bytes freed, '
          'kept ${r.keptReferenced} referenced and ${r.keptRecent} recent, '
          '${r.failedDeletes} refused');
    } catch (e) {
      debugPrint('REEV cache trim: failed: $e');
    }
  });
}

/// The in-use guard. See the library comment for why ten minutes.
const Duration cacheMinAge = Duration(minutes: 10);

/// `Future<Object?> Function(String method, Map<String, dynamic> params)`, the
/// same shape as [StorageRpc] in storage_usage.dart, so a test can pass a fake.
typedef CacheRpc = Future<Object?> Function(
    String method, Map<String, dynamic> params);

/// One cache file as the host describes it.
class CacheFile {
  const CacheFile({required this.path, required this.bytes, required this.mtimeMs});

  final String path;
  final int bytes;
  final int mtimeMs;
}

/// What a prune did, in the same units the instrument reports.
class CachePruneResult {
  const CachePruneResult({
    required this.beforeBytes,
    required this.afterBytes,
    required this.deletedFiles,
    required this.freedBytes,
    required this.keptReferenced,
    required this.keptRecent,
    required this.failedDeletes,
    required this.capBytes,
  });

  /// Measured before any delete, and measured again after: the pair is the
  /// before-and-after of one measurement, not a cap we added.
  final int beforeBytes;
  final int afterBytes;
  final int deletedFiles;
  final int freedBytes;

  /// Files the three exclusions protected. Reported so the page can say why the
  /// cache is still large.
  final int keptReferenced;
  final int keptRecent;

  /// Deletes the host refused. Counted, never swallowed: a silent failure here
  /// looks exactly like a cache that keeps growing.
  final int failedDeletes;

  final int capBytes;

  bool get underCap => afterBytes <= capBytes;
}

/// Every file under [cacheDir], with size and mtime. Directories are walked,
/// symlinks are not followed (the host's readdir reports them as files).
Future<List<CacheFile>> listCacheFiles(
  CacheRpc rpc,
  String cacheDir, {
  int depth = 0,
  int maxDepth = 8,
  int budget = 20000,
  List<CacheFile>? into,
}) async {
  final out = into ?? <CacheFile>[];
  if (depth > maxDepth || out.length >= budget) return out;
  Object? listing;
  try {
    listing = await rpc('host/file/readdir', {'path': cacheDir, 'includeHidden': true});
  } catch (_) {
    // A cache directory that does not exist yet is nothing to prune.
    return out;
  }
  if (listing is! List) return out;
  for (final raw in listing) {
    if (out.length >= budget) break;
    if (raw is! Map) continue;
    final path = '${raw['path'] ?? ''}';
    if (path.isEmpty) continue;
    if (raw['type'] == 'directory') {
      await listCacheFiles(rpc, path,
          depth: depth + 1, maxDepth: maxDepth, budget: budget, into: out);
      continue;
    }
    try {
      final st = await rpc('host/file/stat', {'path': path});
      if (st is Map && st['size'] is num) {
        out.add(CacheFile(
          path: path,
          bytes: (st['size'] as num).toInt(),
          mtimeMs: st['mtimeMs'] is num ? (st['mtimeMs'] as num).toInt() : 0,
        ));
      }
    } catch (_) {
      // Vanished between readdir and stat: not ours to count.
    }
  }
  return out;
}

/// Trim [cacheDir] to [capBytes], oldest first, honouring the three exclusions.
///
/// [isReferenced] answers "does a message still point at this path". [nowMs] is
/// injected so the in-use guard is testable without waiting ten minutes.
Future<CachePruneResult> pruneCache({
  required CacheRpc rpc,
  required String cacheDir,
  required bool Function(String path) isReferenced,
  int capBytes = cacheCapBytes,
  Duration minAge = cacheMinAge,
  int? nowMs,
  String? filesDir,
}) async {
  final files = await listCacheFiles(rpc, cacheDir);
  final before = files.fold<int>(0, (sum, f) => sum + f.bytes);
  final now = nowMs ?? DateTime.now().millisecondsSinceEpoch;
  final attachmentsRoot =
      filesDir == null || filesDir.isEmpty ? null : '$filesDir/attachments';

  // Oldest first: the file that has been idle longest is the one whose owner is
  // least likely to want it back.
  final ordered = [...files]..sort((a, b) => a.mtimeMs.compareTo(b.mtimeMs));

  var live = before;
  var deleted = 0;
  var freed = 0;
  var keptReferenced = 0;
  var keptRecent = 0;
  var failed = 0;

  for (final f in ordered) {
    if (live <= capBytes) break;
    if (now - f.mtimeMs < minAge.inMilliseconds) {
      keptRecent++;
      continue;
    }
    if (attachmentsRoot != null && f.path.startsWith(attachmentsRoot)) {
      keptReferenced++;
      continue;
    }
    if (isReferenced(f.path)) {
      keptReferenced++;
      continue;
    }
    try {
      final ok = await rpc('host/file/deletePath', {'path': f.path});
      if (ok is Map && ok['ok'] == false) {
        failed++;
        continue;
      }
    } catch (_) {
      failed++;
      continue;
    }
    deleted++;
    freed += f.bytes;
    live -= f.bytes;
  }

  // Measure again rather than trusting the arithmetic: a delete that reported
  // success but left the bytes on disk must not be hidden by our own sum.
  final after = (await listCacheFiles(rpc, cacheDir)).fold<int>(0, (s, f) => s + f.bytes);

  return CachePruneResult(
    beforeBytes: before,
    afterBytes: after,
    deletedFiles: deleted,
    freedBytes: freed,
    keptReferenced: keptReferenced,
    keptRecent: keptRecent,
    failedDeletes: failed,
    capBytes: capBytes,
  );
}

/// Compact bytes for the page's own sentence (storage_usage.dart has the exact
/// instrument format; this one is for prose).
String formatCacheBytes(int bytes) {
  if (bytes < 1024) return '$bytes B';
  final kb = bytes / 1024;
  if (kb < 1024) return '${kb.toStringAsFixed(kb >= 10 ? 0 : 1)} KB';
  final mb = kb / 1024;
  if (mb < 1024) return '${mb.toStringAsFixed(mb >= 10 ? 0 : 1)} MB';
  return '${(mb / 1024).toStringAsFixed(2)} GB';
}

// ---------------------------------------------------------------------------
// Which cache files does a message still use?
// ---------------------------------------------------------------------------

/// The paths a transcript still points at, or **null when the question could not
/// be answered**. Null is not empty: the caller must prune nothing on null, which
/// is the difference between "no message uses these files" and "we did not
/// manage to look". A pruner that guesses here deletes someone's attachment and
/// calls it housekeeping.
///
/// The host has no content-grep route (`host/file/searchWorkspaceFiles` matches
/// file *names* in an index, not contents), so this pages through the newest
/// session files with `host/file/readRange` and looks for the cache directory
/// inside them. Bounded on both axes: [maxSessions] newest files and
/// [maxBytesPerFile] bytes each, so the safety check cannot become the next
/// unbounded cost on the same phone that ran out of storage.
///
/// [onUnanswered] is told which call or which decode left the question
/// unanswered. A null with no reason is the shape that made a phone report
/// "could not tell which files a message still uses" with nothing to act on.
Future<Set<String>?> cacheReferences({
  required CacheRpc rpc,
  required String sessionsDir,
  required String cacheDir,
  int maxSessions = 24,
  int maxBytesPerFile = 4 * 1024 * 1024,
  int chunkBytes = 256 * 1024,
  void Function(String reason)? onUnanswered,
}) async {
  Set<String>? stop(String reason) {
    onUnanswered?.call(reason);
    return null;
  }

  if (cacheDir.isEmpty) return stop('the cache directory path is empty');
  final files = <({String path, int mtimeMs})>[];
  // The store is sessions/<sessionId>/messages.jsonl, so a session directory is
  // one level down; a flat layout is accepted too rather than assumed away.
  // Returns null when the scan completed, or the reason it could not.
  Future<String?> scan(String dir, int depth) async {
    Object? listing;
    try {
      listing = await rpc('host/file/readdir', {'path': dir, 'includeHidden': true});
    } catch (e) {
      return 'host/file/readdir($dir) failed: $e';
    }
    if (listing is! List) {
      return 'host/file/readdir($dir) returned ${listing.runtimeType}, not a list';
    }
    for (final raw in listing) {
      if (raw is! Map) continue;
      final path = '${raw['path'] ?? ''}';
      if (path.isEmpty) continue;
      if (raw['type'] == 'directory') {
        if (depth < 2) {
          final reason = await scan(path, depth + 1);
          if (reason != null) return reason;
        }
        continue;
      }
      if (!path.endsWith('.jsonl')) continue;
      Object? st;
      try {
        st = await rpc('host/file/stat', {'path': path});
      } catch (e) {
        return 'host/file/stat($path) failed: $e';
      }
      if (st is! Map) continue;
      files.add((path: path, mtimeMs: st['mtimeMs'] is num ? (st['mtimeMs'] as num).toInt() : 0));
    }
    return null;
  }

  final scanReason = await scan(sessionsDir, 0);
  if (scanReason != null) return stop(scanReason);
  files.sort((a, b) => b.mtimeMs.compareTo(a.mtimeMs));
  final newest = files.take(maxSessions);

  final found = <String>{};
  for (final f in newest) {
    var offset = 0;
    var read = 0;
    while (read < maxBytesPerFile) {
      Object? res;
      try {
        res = await rpc('host/file/readFileRange', {
          'path': f.path,
          'offset': offset,
          'length': chunkBytes,
        });
      } catch (e) {
        return stop('host/file/readFileRange(${f.path}@$offset) failed: $e');
      }
      if (res is! Map) {
        return stop('host/file/readFileRange(${f.path}@$offset) returned '
            '${res.runtimeType}, not a map');
      }
      final b64 = '${res['dataBase64'] ?? ''}';
      final n = res['bytesRead'] is num ? (res['bytesRead'] as num).toInt() : 0;
      if (n <= 0 || b64.isEmpty) break;
      String text;
      try {
        text = utf8.decode(base64Decode(b64), allowMalformed: true);
      } catch (e) {
        return stop('decode(${f.path}@$offset) failed: $e');
      }
      found.addAll(_pathsIn(text, cacheDir));
      offset += n;
      read += n;
    }
  }
  return found;
}

/// Every quoted string in [text] that starts with [prefix]. A JSON line writes a
/// path as a quoted string, so the quote is the boundary: no regex escaping of
/// the prefix, and no half-path that happens to end mid-word.
Set<String> _pathsIn(String text, String prefix) {
  final out = <String>{};
  var from = 0;
  while (true) {
    final at = text.indexOf(prefix, from);
    if (at < 0) break;
    from = at + prefix.length;
    final open = text.lastIndexOf('"', at);
    if (open < 0) continue;
    final close = text.indexOf('"', at);
    if (close < 0) continue;
    final candidate = text.substring(open + 1, close);
    if (candidate.startsWith(prefix)) out.add(candidate);
  }
  return out;
}

/// The last boot prune, for the storage page to read. Null until one has run.
final ValueNotifier<CachePruneResult?> lastCachePrune =
    ValueNotifier<CachePruneResult?>(null);

/// True when the last boot prune refused to delete because it could not check
/// which files a message still uses. The page says so; it never says "clean".
final ValueNotifier<bool> lastCachePruneUnverified = ValueNotifier<bool>(false);

/// The boot prune: answer the reference question, then trim.
///
/// When [cacheReferences] returns null nothing is deleted and
/// [lastCachePruneUnverified] is set: an unverifiable pruner is a pruner that
/// does not run.
Future<CachePruneResult?> pruneCacheOnBoot({
  required CacheRpc rpc,
  required String filesDir,
  required String cacheDir,
  int capBytes = cacheCapBytes,
  int? nowMs,
}) async {
  final refs = await cacheReferences(
    rpc: rpc,
    sessionsDir: '$filesDir/agent/sessions',
    cacheDir: cacheDir,
    onUnanswered: (reason) =>
        debugPrint('REEV cache: attribution unavailable: $reason'),
  );
  if (refs == null) {
    lastCachePruneUnverified.value = true;
    return null;
  }
  lastCachePruneUnverified.value = false;
  final r = await pruneCache(
    rpc: rpc,
    cacheDir: cacheDir,
    isReferenced: (p) => refs.contains(p),
    capBytes: capBytes,
    nowMs: nowMs,
    filesDir: filesDir,
  );
  lastCachePrune.value = r;
  return r;
}
