/// Where the app's own bytes are, measured rather than guessed.
///
/// The host has no storage RPC: `host/file/readdir` returns names and types but
/// no sizes, and `host/file/stat` returns one file's size. So this walks the
/// directories that can grow and adds up `stat` sizes. Read-only, and it never
/// deletes anything - it is an instrument, not a cleanup.
///
/// The five writers are the ones that can grow without bound:
///   files/agent/sessions   messages.jsonl, events.jsonl, wire-spill.jsonl
///   files/rows-spill       rows trimmed past the resident cap
///   files/exec             background job logs (capped at 10 MB per job)
///   files/search           the FTS index
///   cache                  screenshots, staged shares, Flutter temp
///
/// The writers do not account for the whole files directory, and on a phone
/// they accounted for 2.3 MB of 113 MB. So the readout also carries the
/// **composition** of the files directory: one row per top-level entry, measured
/// rather than named, plus an `unattributed` residual so the rows add up to the
/// total or say why they do not. Nothing here guesses what a directory is for;
/// a row is labelled with the entry's own name and path.
///
/// The cache directory carries the same composition for the same reason: the
/// cache row is one number, and a number that grows with nothing under it is the
/// shape that made a phone report a cache figure nobody could attribute.
library;

/// `Future<Object?> Function(String method, Map<String, dynamic> params)`,
/// the same shape as `HostRpc`, so a test can pass a fake.
typedef StorageRpc = Future<Object?> Function(
    String method, Map<String, dynamic> params);

/// One measured directory.
class StorageEntry {
  const StorageEntry({
    required this.label,
    required this.path,
    required this.bytes,
    required this.files,
    this.partial = false,
  });

  final String label;
  final String path;
  final int bytes;
  final int files;

  /// True when the walk hit its entry budget: the number is a floor, not a
  /// total. Saying so is the difference between a measurement and a guess.
  final bool partial;

  StorageEntry copyWith({int? bytes, int? files, bool? partial}) => StorageEntry(
        label: label,
        path: path,
        bytes: bytes ?? this.bytes,
        files: files ?? this.files,
        partial: partial ?? this.partial,
      );
}

/// The whole readout.
class StorageUsage {
  const StorageUsage({
    required this.writers,
    required this.files,
    required this.cache,
    this.children = const [],
    this.unattributed,
    this.cacheChildren = const [],
    this.cacheUnattributed,
  });

  /// The five directories that can grow without bound.
  final List<StorageEntry> writers;

  /// The app's files directory and cache directory, measured separately: the
  /// question "is it files or cache" has one answer each.
  final StorageEntry files;
  final StorageEntry cache;

  /// Every top-level entry inside the files directory, measured, largest first.
  /// This is what the five writers leave out: the rootfs archive and its
  /// unpacked tree, the snapshot store, materialized attachments, and anything
  /// else that landed there.
  final List<StorageEntry> children;

  /// The files directory's bytes that no [children] row accounts for. Zero when
  /// the rows close over [files]; non-zero means the walk could not measure
  /// part of the tree, and it says so rather than leaving the gap implicit.
  final StorageEntry? unattributed;

  /// Every top-level entry inside the cache directory, measured, largest first.
  /// The cache row on its own can only report a number; when that number grows,
  /// this is what says what grew.
  final List<StorageEntry> cacheChildren;

  /// The cache directory's bytes that no [cacheChildren] row accounts for, on
  /// the same rule as [unattributed].
  final StorageEntry? cacheUnattributed;

  int get totalBytes => files.bytes + cache.bytes;
  int get totalFiles => files.files + cache.files;
  bool get partial =>
      files.partial ||
      cache.partial ||
      writers.any((w) => w.partial) ||
      children.any((c) => c.partial) ||
      (unattributed?.partial ?? false) ||
      cacheChildren.any((c) => c.partial) ||
      (cacheUnattributed?.partial ?? false);
}

/// Entries visited before the walk stops counting.
const int storageWalkBudget = 20000;

/// Directory depth the walk follows.
const int storageWalkDepth = 8;

class _Budget {
  int left = storageWalkBudget;
  bool exhausted = false;
  bool take() {
    if (left <= 0) {
      exhausted = true;
      return false;
    }
    left--;
    return true;
  }
}

Future<({int bytes, int files, bool partial})> _measure(
  StorageRpc rpc,
  String path, {
  int depth = 0,
  required _Budget budget,
}) async {
  var bytes = 0;
  var files = 0;
  Object? listing;
  try {
    listing = await rpc('host/file/readdir', {'path': path, 'includeHidden': true});
  } catch (_) {
    // A directory that does not exist yet is zero bytes, not a failure: the
    // first run has no sessions, no spill and no search index.
    return (bytes: 0, files: 0, partial: false);
  }
  if (listing is! List) return (bytes: 0, files: 0, partial: false);
  for (final raw in listing) {
    if (!budget.take()) break;
    if (raw is! Map) continue;
    final childPath = '${raw['path'] ?? ''}';
    if (childPath.isEmpty) continue;
    if (raw['type'] == 'directory') {
      if (depth + 1 >= storageWalkDepth) continue;
      final sub = await _measure(rpc, childPath, depth: depth + 1, budget: budget);
      bytes += sub.bytes;
      files += sub.files;
      continue;
    }
    try {
      final st = await rpc('host/file/stat', {'path': childPath});
      if (st is Map && st['size'] is num) {
        bytes += (st['size'] as num).toInt();
        files += 1;
      }
    } catch (_) {
      // A file that vanished between readdir and stat contributes nothing.
    }
  }
  return (bytes: bytes, files: files, partial: budget.exhausted);
}

/// Measure the five writers plus the files and cache directories.
Future<StorageUsage> loadStorageUsage({
  required StorageRpc rpc,
  required String filesDir,
  required String cacheDir,
}) async {
  Future<StorageEntry> entry(String label, String path) async {
    final m = await _measure(rpc, path, budget: _Budget());
    return StorageEntry(
        label: label, path: path, bytes: m.bytes, files: m.files, partial: m.partial);
  }

  final writers = [
    await entry('chat history', '$filesDir/agent/sessions'),
    await entry('row spill', '$filesDir/rows-spill'),
    await entry('job logs', '$filesDir/exec'),
    await entry('search index', '$filesDir/search'),
    await entry('cache', cacheDir),
  ];
  final files = await entry('app files', filesDir);
  final cache = await entry('app cache', cacheDir);
  final composition = await _composition(rpc, filesDir, files);
  final cacheComposition = await _composition(rpc, cacheDir, cache);
  return StorageUsage(
    writers: writers,
    files: files,
    cache: cache,
    children: composition.children,
    unattributed: composition.unattributed,
    cacheChildren: cacheComposition.children,
    cacheUnattributed: cacheComposition.unattributed,
  );
}

/// One directory, entry by entry, with the residual against [total].
///
/// One row per top-level entry: a directory is walked, a file is one `stat`. The
/// residual is measured against the independent whole-directory walk rather than
/// assumed to be zero, so a tree the composition could not read shows up as a
/// number instead of as a total that quietly disagrees with its parts.
Future<({List<StorageEntry> children, StorageEntry unattributed})> _composition(
  StorageRpc rpc,
  String root,
  StorageEntry total,
) async {
  final budget = _Budget();
  final out = <StorageEntry>[];
  Object? listing;
  try {
    listing = await rpc('host/file/readdir', {'path': root, 'includeHidden': true});
  } catch (_) {
    listing = null;
  }
  if (listing is List) {
    for (final raw in listing) {
      if (!budget.take()) break;
      if (raw is! Map) continue;
      final path = '${raw['path'] ?? ''}';
      if (path.isEmpty) continue;
      final name = path.split('/').lastWhere((s) => s.isNotEmpty, orElse: () => path);
      if (raw['type'] == 'directory') {
        final m = await _measure(rpc, path, depth: 1, budget: budget);
        out.add(StorageEntry(
            label: name, path: path, bytes: m.bytes, files: m.files, partial: m.partial));
        continue;
      }
      var bytes = 0;
      var files = 0;
      try {
        final st = await rpc('host/file/stat', {'path': path});
        if (st is Map && st['size'] is num) {
          bytes = (st['size'] as num).toInt();
          files = 1;
        }
      } catch (_) {
        // Same rule as the walk: a file that will not stat contributes nothing.
      }
      out.add(StorageEntry(label: name, path: path, bytes: bytes, files: files));
    }
  }
  out.sort((a, b) => b.bytes.compareTo(a.bytes));
  var seenBytes = 0;
  var seenFiles = 0;
  for (final e in out) {
    seenBytes += e.bytes;
    seenFiles += e.files;
  }
  final residualBytes = total.bytes - seenBytes;
  final residualFiles = total.files - seenFiles;
  return (
    children: out,
    unattributed: StorageEntry(
      label: 'unattributed',
      path: root,
      bytes: residualBytes < 0 ? 0 : residualBytes,
      files: residualFiles < 0 ? 0 : residualFiles,
      partial: budget.exhausted,
    ),
  );
}

/// Exact bytes with thousands separators, and a compact form beside it. No
/// rounding replaces the number itself: the instrument reports, it does not
/// summarise.
String formatBytes(int bytes) {
  final digits = '$bytes';
  final buf = StringBuffer();
  for (var i = 0; i < digits.length; i++) {
    if (i > 0 && (digits.length - i) % 3 == 0) buf.write(',');
    buf.write(digits[i]);
  }
  final exact = buf.toString();
  const units = ['KB', 'MB', 'GB', 'TB'];
  var value = bytes / 1024;
  var unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit++;
  }
  if (bytes < 1024) return '$exact B';
  return '$exact B (${value.toStringAsFixed(value >= 10 ? 0 : 1)} ${units[unit]})';
}
