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

import 'dart:convert';

import 'package:reev_l10n/reev_l10n.dart';

/// `Future<Object?> Function(String method, Map<String, dynamic> params)`,
/// the same shape as `HostRpc`, so a test can pass a fake.
typedef StorageRpc = Future<Object?> Function(
    String method, Map<String, dynamic> params);

/// One measured child of the app root, as the device's own filesystem sees it.
typedef AppRootChild = ({String name, String path, int bytes, int files});

/// The app root's total plus the children beside files/ and cache/.
typedef AppRootReadout = ({int bytes, int files, List<AppRootChild> children});

/// Measures the app's data directory. Injected because `host/file/readdir` is
/// rooted at the workspace and the files/ and cache/ directories, so a writer
/// living beside them - the WebView data directory, for one - has no row here
/// at all, and that is the shape that let a cache number go unattributed.
typedef AppRootMeasurer = Future<AppRootReadout> Function(String appRoot);

/// The file the maintenance loop writes what it last did into. Absent means the
/// loop has not run on this device, which is a fact and not an error.
const String maintenanceStatusFile = 'maintenance.json';

/// The growth document the hub's ledger writes, beside [maintenanceStatusFile].
///
/// The writer publishes it on its own timer, one window at a time, and a reader
/// never rebuilds it: the whole value of the document is that its numbers came
/// from the loop that took them, so what leaves the device is the file itself.
const String diskGrowthFile = 'disk-growth.json';

/// What happened when the growth document was handed to the share sheet.
///
/// Three outcomes, kept apart because the page says a different sentence for
/// each: nothing recorded yet is a device where the ledger has not written, and
/// a share that failed is a device that has the document and no way to send it.
/// Folding them together would tell a person their measurement does not exist
/// when the only thing missing is a recipient.
enum DiskGrowthShare { shared, absent, failed }

/// Share the growth document as it is on disk.
///
/// [share] receives the path, never the bytes: the platform hands the recipient a
/// URI at that file, so what leaves the device is the writer's own document.
///
/// Absent and empty are one answer on purpose. A file that exists with no bytes
/// in it is a half-written document, and sharing it would send a reader a
/// document that parses as nothing; "nothing recorded yet" is the honest answer
/// for both.
Future<DiskGrowthShare> shareDiskGrowth({
  required StorageRpc rpc,
  required String filesDir,
  required Future<bool> Function(String path) share,
}) async {
  final path = '$filesDir/$diskGrowthFile';
  var size = 0;
  try {
    final st = await rpc('host/file/stat', {'path': path});
    if (st is Map && st['size'] is num) size = (st['size'] as num).toInt();
  } catch (_) {
    // A stat that throws is the answer "not there": the ledger has not written
    // on this device yet, which is the outcome the page has a sentence for.
    return DiskGrowthShare.absent;
  }
  if (size <= 0) return DiskGrowthShare.absent;
  try {
    return await share(path) ? DiskGrowthShare.shared : DiskGrowthShare.failed;
  } catch (_) {
    return DiskGrowthShare.failed;
  }
}

/// The document version this build reads. The writer bumps it only when a field
/// changes meaning, never when one is added, so a document from a newer build is
/// the one case where this reader must say it cannot read it.
const int maintenanceStatusVersion = 1;

/// What the page got when it asked for the loop's status.
///
/// Three outcomes, kept apart on purpose: never ran (no document), read it (a
/// document this build understands), and a document written by a newer build.
/// Folding the third into the first would report a device where the pass does
/// run as a device where it never has, which is the wrong direction to be wrong
/// in.
class MaintenanceReadout {
  const MaintenanceReadout({this.status, this.tooNewVersion});

  final MaintenanceStatus? status;

  /// Set when the document names a version newer than [maintenanceStatusVersion].
  final int? tooNewVersion;

  /// No document at all: the loop has not run on this device.
  bool get neverRan => status == null && tooNewVersion == null;
}

/// What the maintenance loop last did, as the loop itself published it.
///
/// Every field is the pass's own word: the fold happened or it did not, the
/// errors are the stores' own strings. Nothing here is inferred from a
/// timestamp. The one derived reading is whether the loop is still looking,
/// which is [intervalS] against the heartbeat, and it is only ever used to say
/// the loop has stopped.
class MaintenanceStatus {
  const MaintenanceStatus({
    required this.startedMs,
    required this.tickMs,
    required this.intervalS,
    required this.runs,
    required this.ftsMaintained,
    required this.snapshotsRemoved,
    required this.snapshotBytesFreed,
    required this.attachmentsRemoved,
    required this.attachmentsBytes,
    required this.errors,
    this.transcriptBytesFreed,
    this.transcriptsTrimmed,
    this.lastRunMs,
  });

  /// When the loop started (epoch ms).
  final int startedMs;

  /// The last time the loop looked, whether or not a pass was due (epoch ms).
  final int tickMs;

  /// The interval the loop ticks at, in seconds.
  final int intervalS;

  /// Passes the loop has run since it started.
  final int runs;

  /// When the last pass finished (epoch ms), null when none has.
  final int? lastRunMs;

  final bool ftsMaintained;
  final int snapshotsRemoved;
  final int snapshotBytesFreed;

  /// Transcript bytes the per-session budget reclaimed, or null when the
  /// document does not carry the field.
  ///
  /// Null is not zero: a hub from before the transcript budget existed reports
  /// nothing here, and a reader that folded that into zero would tell the user
  /// the pass freed no bytes when the pass was never asked to.
  final int? transcriptBytesFreed;

  /// Sessions whose oldest tool output was degraded to fit the budget, or null
  /// when the document does not carry the field. Null is not zero, for the same
  /// reason as [transcriptBytesFreed].
  final int? transcriptsTrimmed;

  final int attachmentsRemoved;
  final int attachmentsBytes;
  final List<String> errors;

  /// Null when the document is not the one this build writes: a reader that
  /// guessed at a partial object would show numbers nobody measured.
  static MaintenanceStatus? fromJson(Object? raw) {
    if (raw is! Map) return null;
    final started = raw['started_ms'];
    final tick = raw['tick_ms'];
    final interval = raw['interval_s'];
    final runs = raw['runs'];
    if (started is! num || tick is! num || interval is! num || runs is! num) {
      return null;
    }
    final last = raw['last_run_ms'];
    final errors = raw['errors'];
    return MaintenanceStatus(
      startedMs: started.toInt(),
      tickMs: tick.toInt(),
      intervalS: interval.toInt(),
      runs: runs.toInt(),
      lastRunMs: last is num ? last.toInt() : null,
      ftsMaintained: raw['fts_maintained'] == true,
      snapshotsRemoved: (raw['snapshots_removed'] as num?)?.toInt() ?? 0,
      snapshotBytesFreed: (raw['snapshot_bytes_freed'] as num?)?.toInt() ?? 0,
      // No `?? 0` on these two: absent has to stay absent so the sentence can
      // say nothing instead of saying zero. The document is written by a hub
      // that may predate the transcript budget, and a zero it never measured is
      // the one reading that would look like a pass that found nothing.
      transcriptBytesFreed: (raw['transcript_bytes_freed'] as num?)?.toInt(),
      transcriptsTrimmed: (raw['transcripts_trimmed'] as num?)?.toInt(),
      attachmentsRemoved: (raw['attachments_removed'] as num?)?.toInt() ?? 0,
      attachmentsBytes: (raw['attachments_bytes'] as num?)?.toInt() ?? 0,
      errors: errors is List ? errors.map((e) => '$e').toList() : const [],
    );
  }

  /// True when the last pass found nothing to do, said by the pass and not by
  /// the absence of a number.
  bool get nothingToDo =>
      !ftsMaintained &&
      snapshotsRemoved == 0 &&
      // A document that predates the transcript budget did not trim anything,
      // so an absent field is a zero here and not a claim: the pass could not
      // have done transcript work it has no field for.
      (transcriptsTrimmed ?? 0) == 0 &&
      (transcriptBytesFreed ?? 0) == 0 &&
      attachmentsRemoved == 0 &&
      attachmentsBytes == 0 &&
      errors.isEmpty;
}

/// Read the loop's status file.
///
/// No file, or a file this build cannot parse, is [MaintenanceReadout.neverRan]:
/// the page says the pass has not run rather than inventing numbers. A document
/// whose version is newer than [maintenanceStatusVersion] is its own outcome, so
/// a future writer cannot make every device claim the loop never ran.
Future<MaintenanceReadout> loadMaintenanceStatus(
    StorageRpc rpc, String filesDir) async {
  Object? r;
  try {
    r = await rpc('host/file/readFileRange', {
      'path': '$filesDir/$maintenanceStatusFile',
      'offset': 0,
      'length': 65536,
    });
  } catch (_) {
    return const MaintenanceReadout();
  }
  if (r is! Map) return const MaintenanceReadout();
  final b64 = r['dataBase64'];
  if (b64 is! String || b64.isEmpty) return const MaintenanceReadout();
  final Object? doc;
  try {
    doc = jsonDecode(utf8.decode(base64.decode(b64)));
  } catch (_) {
    return const MaintenanceReadout();
  }
  if (doc is! Map) return const MaintenanceReadout();
  final version = doc['version'];
  if (version is! num) return const MaintenanceReadout();
  if (version.toInt() > maintenanceStatusVersion) {
    return MaintenanceReadout(tooNewVersion: version.toInt());
  }
  return MaintenanceReadout(status: MaintenanceStatus.fromJson(doc));
}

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
    this.appRoot,
    this.appRootChildren = const [],
    this.maintenance = const MaintenanceReadout(),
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

  /// The app's own data directory - the parent of files/ and cache/ - measured
  /// on the device with dart:io, because the host rpc cannot see it.
  final StorageEntry? appRoot;

  /// Its top-level entries other than files/ and cache/, largest first. The
  /// WebView's data directory is one of these, which is the whole point.
  final List<StorageEntry> appRootChildren;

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

  /// What the maintenance loop last did, and whether this build could read it.
  final MaintenanceReadout maintenance;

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
  var partial = false;
  Object? listing;
  try {
    listing = await rpc('host/file/readdir', {'path': path, 'includeHidden': true});
  } catch (_) {
    // A directory that does not exist yet is zero bytes, not a failure: the
    // first run has no sessions, no spill and no search index. A directory that
    // is there and could not be read is a different claim, and the error alone
    // does not say which one this is - so ask the host whether the path exists
    // rather than reading a failed read as a measured zero.
    return (bytes: 0, files: 0, partial: await _exists(rpc, path));
  }
  if (listing is! List) return (bytes: 0, files: 0, partial: true);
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
      partial = partial || sub.partial;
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
  return (bytes: bytes, files: files, partial: partial || budget.exhausted);
}

/// Whether the path is there at all, so a failed readdir can tell "nothing here
/// yet" from "here and unreadable". A stat that throws is the answer "no".
Future<bool> _exists(StorageRpc rpc, String path) async {
  try {
    final st = await rpc('host/file/stat', {'path': path});
    return st is Map;
  } catch (_) {
    return false;
  }
}

/// Measure the five writers plus the files and cache directories.
Future<StorageUsage> loadStorageUsage({
  required StorageRpc rpc,
  required String filesDir,
  required String cacheDir,
  required ReevL10n r,
  String? appRootDir,
  AppRootMeasurer? measureAppRoot,
}) async {
  // r is also the name of the app-root measurement below, which shadows the
  // catalog for the whole closure.
  final l10n = r;
  Future<StorageEntry> entry(String label, String path) async {
    final m = await _measure(rpc, path, budget: _Budget());
    return StorageEntry(
        label: label, path: path, bytes: m.bytes, files: m.files, partial: m.partial);
  }

  final writers = [
    await entry(r.storageLabelChatHistory, '$filesDir/agent/sessions'),
    await entry(r.storageLabelRowSpill, '$filesDir/rows-spill'),
    await entry(r.storageLabelJobLogs, '$filesDir/exec'),
    await entry(r.storageLabelSearchIndex, '$filesDir/search'),
    await entry(r.storageLabelCache, cacheDir),
  ];
  final files = await entry(r.storageLabelAppFiles, filesDir);
  final cache = await entry(r.storageLabelAppCache, cacheDir);
  StorageEntry? appRoot;
  final appRootChildren = <StorageEntry>[];
  if (appRootDir != null && measureAppRoot != null) {
    try {
      final r = await measureAppRoot(appRootDir);
      appRoot = StorageEntry(
          label: l10n.storageLabelAppRoot, path: appRootDir, bytes: r.bytes, files: r.files, partial: false);
      for (final c in r.children) {
        appRootChildren.add(StorageEntry(
            label: c.name, path: c.path, bytes: c.bytes, files: c.files, partial: false));
      }
    } catch (_) {
      // A directory the app cannot read is not a zero: leave the rows out.
    }
  }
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
    appRoot: appRoot,
    appRootChildren: appRootChildren,
    maintenance: await loadMaintenanceStatus(rpc, filesDir),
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
      label: kUnattributedLabel,
      path: root,
      bytes: residualBytes < 0 ? 0 : residualBytes,
      files: residualFiles < 0 ? 0 : residualFiles,
      partial: budget.exhausted,
    ),
  );
}

/// The residual row's label as the builder writes it. It is an identifier, not
/// prose: the page swaps it for the catalog's word, because a builder with no
/// context cannot know the language.
const String kUnattributedLabel = 'unattributed';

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

/// The maintenance line, as one sentence, from the pass's own report.
///
/// Four states and no more: never ran, could not finish, did something, found
/// nothing to do. A stopped loop is said on top of whichever of those is true,
/// because "the pass last ran an hour ago" and "the loop is still looking" are
/// two different facts and a reader needs both.
String maintenanceLine(MaintenanceReadout readout, DateTime now, ReevL10n l) {
  String ago(int ms) {
    final d = now.millisecondsSinceEpoch - ms;
    if (d < 60000) return l.commonJustNow;
    if (d < 3600000) return l.commonMinutesAgo(d ~/ 60000);
    if (d < 86400000) return l.commonHoursAgo(d ~/ 3600000);
    return l.commonDaysAgo(d ~/ 86400000);
  }

  final tooNew = readout.tooNewVersion;
  if (tooNew != null) {
    return l.storageMaintenancePrefix(l.storageMaintenanceNewerBuild(
        '$tooNew', '$maintenanceStatusVersion'));
  }
  final s = readout.status;
  if (s == null) return l.storageMaintenancePrefix(l.storageMaintenanceNeverRan);
  final last = s.lastRunMs;
  final String body;
  if (s.errors.isNotEmpty) {
    body = l.storageMaintenanceCouldNotFinish(
        last == null ? l.storageMaintenanceRunUnknown : ago(last),
        s.errors.first);
  } else if (last == null) {
    body = l.storageMaintenanceNoPassYet(s.intervalS);
  } else if (s.nothingToDo) {
    body = l.storageMaintenanceNothingToDo(ago(last));
  } else {
    final did = <String>[
      if (s.ftsMaintained) l.storageMaintenanceFoldedIndex,
      if (s.snapshotsRemoved > 0)
        l.storageMaintenanceRemovedSnapshots(
            s.snapshotsRemoved, formatBytes(s.snapshotBytesFreed)),
      // Both numbers or neither: a document carrying the count and not the
      // bytes would otherwise print "0 B" for a pass that did free bytes.
      if (s.transcriptsTrimmed != null &&
          s.transcriptsTrimmed! > 0 &&
          s.transcriptBytesFreed != null)
        l.storageMaintenanceTrimmedTranscripts(
            s.transcriptsTrimmed!, formatBytes(s.transcriptBytesFreed!)),
      if (s.attachmentsRemoved > 0)
        l.storageMaintenanceRemovedAttachments(
            s.attachmentsRemoved, formatBytes(s.attachmentsBytes)),
    ];
    body = l.storageMaintenanceDid(
        ago(last),
        did.isEmpty
            ? l.storageMaintenanceChangedNothing
            : did.join(l.commonListSeparator));
  }
  final stale = now.millisecondsSinceEpoch - s.tickMs > s.intervalS * 2000;
  final heartbeat = stale ? l.storageMaintenanceStaleLoop(ago(s.tickMs)) : '';
  return l.storageMaintenancePrefix('$body$heartbeat');
}
