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
  const StorageUsage({required this.writers, required this.files, required this.cache});

  /// The five directories that can grow without bound.
  final List<StorageEntry> writers;

  /// The app's files directory and cache directory, measured separately: the
  /// question "is it files or cache" has one answer each.
  final StorageEntry files;
  final StorageEntry cache;

  int get totalBytes => files.bytes + cache.bytes;
  int get totalFiles => files.files + cache.files;
  bool get partial => files.partial || cache.partial || writers.any((w) => w.partial);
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
  return StorageUsage(
    writers: writers,
    files: await entry('app files', filesDir),
    cache: await entry('app cache', cacheDir),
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
