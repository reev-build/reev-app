import 'dart:convert';

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' show MaterialApp, TextButton;
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/screens/storage_usage_page.dart';
import 'package:reev_app/shell/storage_usage.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';

final l = lookupReevL10n(const Locale('en'));

/// A virtual filesystem behind the two host RPCs the walk uses. `dirs` maps a
/// directory path to its children; `sizes` maps a file path to its byte size.
class FakeFs {
  FakeFs({
    required this.dirs,
    required this.sizes,
    this.failDirs = const {},
    this.contents = const {},
  });

  final Map<String, List<Map<String, Object?>>> dirs;
  final Map<String, int> sizes;
  final Set<String> failDirs;

  /// Path -> file text, served through the same range read the real host
  /// answers, so the reader is exercised on the wire shape it will see.
  final Map<String, String> contents;
  int readdirCalls = 0;
  int statCalls = 0;

  Future<Object?> rpc(String method, Map<String, dynamic> params) async {
    final path = '${params['path']}';
    switch (method) {
      case 'host/file/readdir':
        readdirCalls++;
        if (failDirs.contains(path)) throw StateError('not found: $path');
        final children = dirs[path];
        if (children == null) throw StateError('not found: $path');
        return children;
      case 'host/file/readFileRange':
        final text = contents[path];
        if (text == null) throw StateError('not found: $path');
        final bytes = utf8.encode(text);
        final offset = (params['offset'] as num?)?.toInt() ?? 0;
        final length = (params['length'] as num?)?.toInt() ?? bytes.length;
        final slice = bytes.sublist(offset, (offset + length).clamp(0, bytes.length));
        return {
          'path': path,
          'dataBase64': base64Encode(slice),
          'bytesRead': slice.length,
        };
      case 'host/file/stat':
        statCalls++;
        final size = sizes[path];
        if (size == null) {
          // A real host stats directories too; the walk asks whether a path it
          // could not read is there at all.
          if (dirs.containsKey(path)) return {'path': path, 'type': 'directory'};
          throw StateError('not found: $path');
        }
        return {'path': path, 'size': size, 'type': 'file'};
      default:
        throw StateError('unexpected method $method');
    }
  }
}

Map<String, Object?> file(String path) => {'path': path, 'type': 'file'};
Map<String, Object?> dir(String path) => {'path': path, 'type': 'directory'};

void main() {
  late final ReevL10n _r;
  setUpAll(() async {
    _r = await ReevL10n.delegate.load(const Locale('en'));
  });

  test('sums sizes per writer, and files and cache separately', () async {
    final fs = FakeFs(
      dirs: {
        '/files': [
          dir('/files/agent'),
          dir('/files/rows-spill'),
          dir('/files/exec')
        ],
        '/files/agent': [dir('/files/agent/sessions')],
        '/files/agent/sessions': [dir('/files/agent/sessions/s1')],
        '/files/agent/sessions/s1': [
          file('/files/agent/sessions/s1/messages.jsonl'),
          file('/files/agent/sessions/s1/events.jsonl'),
        ],
        '/files/rows-spill': [file('/files/rows-spill/rows-spill.jsonl')],
        '/files/exec': [file('/files/exec/job-1.log')],
        '/cache': [dir('/cache/browser-shots')],
        '/cache/browser-shots': [file('/cache/browser-shots/shot.png')],
      },
      sizes: {
        '/files/agent/sessions/s1/messages.jsonl': 4000,
        '/files/agent/sessions/s1/events.jsonl': 1000,
        '/files/rows-spill/rows-spill.jsonl': 250,
        '/files/exec/job-1.log': 64,
        '/cache/browser-shots/shot.png': 9000,
      },
    );
    final u = await loadStorageUsage(
      r: _r,
        rpc: fs.rpc, filesDir: '/files', cacheDir: '/cache');
    expect(u.writers[0].bytes, 5000, reason: 'chat history walks nested dirs');
    expect(u.writers[0].files, 2);
    expect(u.writers[1].bytes, 250);
    expect(u.writers[2].bytes, 64);
    expect(u.writers[4].bytes, 9000, reason: 'cache row is the cache dir');
    expect(u.files.bytes, 5314);
    expect(u.cache.bytes, 9000);
    expect(u.totalBytes, 14314, reason: 'total is files + cache, not writers');
    expect(u.totalFiles, 5);
    expect(u.partial, isFalse);
  });

  test('a missing directory is zero, not a failure', () async {
    final fs = FakeFs(dirs: {}, sizes: {});
    final u = await loadStorageUsage(
      r: _r,
        rpc: fs.rpc, filesDir: '/files', cacheDir: '/cache');
    expect(u.writers.every((w) => w.bytes == 0), isTrue);
    expect(u.totalBytes, 0);
    expect(u.partial, isFalse);
  });

  test('a directory that was listed and then could not be read is not zero',
      () async {
    final fs = FakeFs(
      dirs: {
        '/files': [dir('/files/rows-spill')],
        '/files/rows-spill': [file('/files/rows-spill/rows.jsonl')],
      },
      sizes: {'/files/rows-spill/rows.jsonl': 120},
      failDirs: {'/files/rows-spill'},
    );
    final u = await loadStorageUsage(
        r: _r, rpc: fs.rpc, filesDir: '/files', cacheDir: '/cache');
    expect(u.writers[1].partial, isTrue,
        reason: 'the directory is there and the read threw');
    expect(u.writers[1].bytes, 0);
    expect(u.partial, isTrue,
        reason: 'a failed read must not read as a measured zero');
  });

  test('a file that vanishes between readdir and stat contributes nothing',
      () async {
    final fs = FakeFs(
      dirs: {
        '/files': [file('/files/gone.jsonl'), file('/files/kept.jsonl')],
      },
      sizes: {'/files/kept.jsonl': 10},
    );
    final u = await loadStorageUsage(
      r: _r,
        rpc: fs.rpc, filesDir: '/files', cacheDir: '/cache');
    expect(u.files.bytes, 10);
    expect(u.files.files, 1);
  });

  test('entries without a path are skipped rather than counted as zero-size',
      () async {
    final fs = FakeFs(
      dirs: {
        '/files': [
          {'type': 'file'},
          file('/files/kept.jsonl'),
        ],
      },
      sizes: {'/files/kept.jsonl': 7},
    );
    final u = await loadStorageUsage(
      r: _r,
        rpc: fs.rpc, filesDir: '/files', cacheDir: '/cache');
    expect(u.files.bytes, 7);
  });

  test('depth is bounded so a symlink loop cannot hang the walk', () async {
    // Each directory points at a child with the same name shape: without a
    // depth cap this never returns.
    final dirs = <String, List<Map<String, Object?>>>{};
    for (var i = 0; i < 40; i++) {
      dirs['/deep/$i'] = [dir('/deep/${i + 1}'), file('/deep/$i/f')];
    }
    final sizes = {for (var i = 0; i < 40; i++) '/deep/$i/f': 1};
    final fs = FakeFs(dirs: dirs, sizes: sizes);
    final u = await loadStorageUsage(
      r: _r,
        rpc: fs.rpc, filesDir: '/deep/0', cacheDir: '/cache');
    expect(u.files.bytes, lessThanOrEqualTo(storageWalkDepth));
    expect(u.partial, isFalse);
  });


  test('the cache composition names what is in the cache, largest first',
      () async {
    // The cache row alone can only say a number. When it grows, the page has to
    // be able to say what grew, which is the difference between a number he has
    // to clear and a number he can act on.
    final fs = FakeFs(
      dirs: {
        '/files': [],
        '/cache': [
          dir('/cache/browser-shots'),
          file('/cache/tmp.bin'),
          dir('/cache/flutter'),
        ],
        '/cache/browser-shots': [
          file('/cache/browser-shots/shot-1.png'),
          file('/cache/browser-shots/shot-2.png'),
        ],
        '/cache/flutter': [file('/cache/flutter/asset')],
      },
      sizes: {
        '/cache/browser-shots/shot-1.png': 5000,
        '/cache/browser-shots/shot-2.png': 4000,
        '/cache/tmp.bin': 500,
        '/cache/flutter/asset': 20,
      },
    );
    final u = await loadStorageUsage(
      r: _r,
        rpc: fs.rpc, filesDir: '/files', cacheDir: '/cache');
    expect(u.cache.bytes, 9520, reason: 'the cache row is still the whole dir');
    expect(u.cacheChildren.map((e) => e.label).toList(),
        ['browser-shots', 'tmp.bin', 'flutter'],
        reason: 'one row per top-level entry, largest first, by its own name');
    expect(u.cacheChildren.map((e) => e.bytes).toList(), [9000, 500, 20]);
    expect(u.cacheChildren.first.files, 2);
    expect(u.cacheUnattributed, isNotNull);
    expect(u.cacheUnattributed!.bytes, 0,
        reason: 'the rows close over the total, so the residual is zero');
  });


  /// The exact document the Rust side writes: field names as serde emits them.
  String statusJson({
    int runs = 1,
    int? lastRunMs = 1000,
    bool fts = true,
    int snapshots = 0,
    int attachments = 0,
    int attachmentsBytes = 0,
    int? transcriptBytes,
    int? transcripts,
    List<String> errors = const [],
  }) =>
      jsonEncode({
        'version': 1,
        'started_ms': 500,
        'tick_ms': 1000,
        'interval_s': 600,
        'runs': runs,
        'last_run_ms': lastRunMs,
        'fts_maintained': fts,
        'snapshots_removed': snapshots,
        'snapshot_bytes_freed': 0,
        'attachments_removed': attachments,
        'attachments_bytes': attachmentsBytes,
        'errors': errors,
        // Absent unless a test asks for them: a hub from before the transcript
        // budget writes no such field, and that is the shape to start from.
        'transcript_bytes_freed': ?transcriptBytes,
        'transcripts_trimmed': ?transcripts,
      });

  test('the maintenance line says the pass has not run when there is no file',
      () async {
    final fs = FakeFs(dirs: {'/files': []}, sizes: {});
    final u = await loadStorageUsage(
      r: _r,
        rpc: fs.rpc, filesDir: '/files', cacheDir: '/cache');
    expect(u.maintenance.neverRan, isTrue);
    expect(maintenanceLine(u.maintenance, DateTime.now(), l),
        'maintenance: the pass has not run on this device');
  });

  test('the maintenance line repeats what the pass reported', () async {
    final now = DateTime.fromMillisecondsSinceEpoch(1000 + 5 * 60 * 1000);
    final fs = FakeFs(
      dirs: {'/files': []},
      sizes: {},
      contents: {'/files/maintenance.json': statusJson()},
    );
    final u = await loadStorageUsage(
      r: _r,
        rpc: fs.rpc, filesDir: '/files', cacheDir: '/cache');
    expect(u.maintenance.status, isNotNull);
    expect(u.maintenance.status!.runs, 1);
    expect(maintenanceLine(u.maintenance, now, l),
        'maintenance: last run 5m ago, folded the search index');
  });

  test('a pass that found nothing says so, and does not read as a fold',
      () async {
    final now = DateTime.fromMillisecondsSinceEpoch(1000 + 60000);
    final fs = FakeFs(
      dirs: {'/files': []},
      sizes: {},
      contents: {
        '/files/maintenance.json': statusJson(fts: false),
      },
    );
    final u = await loadStorageUsage(
      r: _r,
        rpc: fs.rpc, filesDir: '/files', cacheDir: '/cache');
    expect(maintenanceLine(u.maintenance, now, l),
        'maintenance: last run 1m ago, nothing to do');
  });

  test('a document without the transcript fields does not read as a zero',
      () async {
    // The trap this guards: a `?? 0` on a field the document does not carry
    // turns "the hub never measured this" into "the pass freed 0 bytes", which
    // reads like a pass that looked and found nothing. Absent stays absent, and
    // the sentence says nothing about transcripts rather than saying zero.
    final now = DateTime.fromMillisecondsSinceEpoch(1000 + 60000);
    final fs = FakeFs(
      dirs: {'/files': []},
      sizes: {},
      contents: {'/files/maintenance.json': statusJson()},
    );
    final u = await loadStorageUsage(
      r: _r,
        rpc: fs.rpc, filesDir: '/files', cacheDir: '/cache');
    expect(u.maintenance.status!.transcriptsTrimmed, isNull,
        reason: 'absent is not zero');
    expect(u.maintenance.status!.transcriptBytesFreed, isNull,
        reason: 'absent is not zero');
    final line = maintenanceLine(u.maintenance, now, l);
    expect(line, 'maintenance: last run 1m ago, folded the search index');
    expect(line, isNot(contains('0 B')), reason: 'no invented zero');
    expect(line, isNot(contains('session')));
  });

  test('a pass that trimmed transcripts says how many and how much',
      () async {
    final now = DateTime.fromMillisecondsSinceEpoch(1000 + 60000);
    final fs = FakeFs(
      dirs: {'/files': []},
      sizes: {},
      contents: {
        '/files/maintenance.json':
            statusJson(transcripts: 3, transcriptBytes: 4096),
      },
    );
    final u = await loadStorageUsage(
      r: _r,
        rpc: fs.rpc, filesDir: '/files', cacheDir: '/cache');
    final line = maintenanceLine(u.maintenance, now, l);
    expect(line,
        contains('trimmed the oldest tool output in 3 sessions '
            '(${formatBytes(4096)})'));
    expect(line, startsWith('maintenance: last run 1m ago, folded the search '
        'index, trimmed'));
  });

  test('a document with the count and not the bytes says nothing, not 0 B',
      () async {
    // A half-written document (count present, bytes absent) must not become
    // "trimmed 2 sessions (0 B)": the size would be a number nothing reported.
    final now = DateTime.fromMillisecondsSinceEpoch(1000 + 60000);
    final fs = FakeFs(
      dirs: {'/files': []},
      sizes: {},
      contents: {'/files/maintenance.json': statusJson(transcripts: 2)},
    );
    final u = await loadStorageUsage(
      r: _r,
        rpc: fs.rpc, filesDir: '/files', cacheDir: '/cache');
    final line = maintenanceLine(u.maintenance, now, l);
    expect(line, isNot(contains('session')));
    expect(line, isNot(contains('0 B')));
  });

  test('a pass that trimmed only transcripts is not read as nothing to do',
      () async {
    final now = DateTime.fromMillisecondsSinceEpoch(1000 + 60000);
    final fs = FakeFs(
      dirs: {'/files': []},
      sizes: {},
      contents: {
        '/files/maintenance.json':
            statusJson(fts: false, transcripts: 1, transcriptBytes: 2048),
      },
    );
    final u = await loadStorageUsage(
      r: _r,
        rpc: fs.rpc, filesDir: '/files', cacheDir: '/cache');
    final line = maintenanceLine(u.maintenance, now, l);
    expect(line, contains('trimmed the oldest tool output in 1 session'));
    expect(line, isNot(contains('nothing to do')));
  });

  test('a pass that could not finish carries the store\'s own words', () async {
    final now = DateTime.fromMillisecondsSinceEpoch(1000 + 60000);
    final fs = FakeFs(
      dirs: {'/files': []},
      sizes: {},
      contents: {
        '/files/maintenance.json': statusJson(errors: ['fts open: disk I/O error']),
      },
    );
    final u = await loadStorageUsage(
      r: _r,
        rpc: fs.rpc, filesDir: '/files', cacheDir: '/cache');
    expect(maintenanceLine(u.maintenance, now, l),
        'maintenance: last run 1m ago, could not finish: fts open: disk I/O error');
  });

  test('a loop that stopped looking is said on top of the last run', () async {
    // The heartbeat is 1000 ms; one interval is 600 s, so two intervals later
    // the loop has clearly not looked.
    final now = DateTime.fromMillisecondsSinceEpoch(1000 + 3 * 600 * 1000);
    final fs = FakeFs(
      dirs: {'/files': []},
      sizes: {},
      contents: {'/files/maintenance.json': statusJson()},
    );
    final u = await loadStorageUsage(
      r: _r,
        rpc: fs.rpc, filesDir: '/files', cacheDir: '/cache');
    final line = maintenanceLine(u.maintenance, now, l);
    expect(line, contains('folded the search index'));
    expect(line, contains('the loop last looked'));
    expect(line, contains('and has not since'));
  });

  test('a file that is not this document is reported as never having run',
      () async {
    final fs = FakeFs(
      dirs: {'/files': []},
      sizes: {},
      contents: {'/files/maintenance.json': '{"something":"else"}'},
    );
    final u = await loadStorageUsage(
      r: _r,
        rpc: fs.rpc, filesDir: '/files', cacheDir: '/cache');
    expect(u.maintenance.neverRan, isTrue);
  });

  test('a document from a newer build is said, not read as never having run',
      () async {
    // A field added later must not turn every device into "the pass has not
    // run": the version is the gate, and a newer one is its own sentence.
    final newer = jsonEncode({
      'version': 2,
      'started_ms': 500,
      'tick_ms': 1000,
      'interval_s': 600,
      'runs': 3,
      'last_run_ms': 900,
      'fts_maintained': true,
      'future_field': 'whatever this build does not know',
    });
    final fs = FakeFs(
      dirs: {'/files': []},
      sizes: {},
      contents: {'/files/maintenance.json': newer},
    );
    final u = await loadStorageUsage(
      r: _r,
        rpc: fs.rpc, filesDir: '/files', cacheDir: '/cache');
    expect(u.maintenance.neverRan, isFalse);
    expect(u.maintenance.tooNewVersion, 2);
    expect(maintenanceLine(u.maintenance, DateTime.now(), l),
        'maintenance: the status was written by a newer build (version 2); '
        'this build reads version 1');
  });

  testWidgets('the page renders one row per path with the exact byte count',
      (t) async {
    // The readout is now longer than a phone viewport, and a ListView builds
    // only what is on screen: give the test a surface tall enough that every
    // row exists, so the assertions are about the page and not about scroll.
    t.view.physicalSize = const Size(1200, 4000);
    t.view.devicePixelRatio = 1.0;
    addTearDown(t.view.reset);
    final fs = FakeFs(
      dirs: {
        '/files': [
          dir('/files/rows-spill'),
          // The rootfs archive sits in the files directory as one top-level
          // file, and no writer row covers it: it is the entry that made 113 MB
          // unexplainable.
          file('/files/debian-rootfs.tar.xz'),
        ],
        '/files/rows-spill': [file('/files/rows-spill/rows-spill.jsonl')],
        '/cache': [file('/cache/shot.png')],
      },
      sizes: {
        '/files/rows-spill/rows-spill.jsonl': 250,
        '/files/debian-rootfs.tar.xz': 4000,
        '/cache/shot.png': 9000,
      },
    );
    await t.pumpWidget(MaterialApp(
      locale: const Locale('en'),
      localizationsDelegates: AppL10n.delegates,
      supportedLocales: AppL10n.supportedLocales,
      theme: ReevTheme.zaiDark(),
      home: StorageUsagePage(
        load: () => loadStorageUsage(
      r: _r,
            rpc: fs.rpc, filesDir: '/files', cacheDir: '/cache'),
      ),
    ));
    await t.pumpAndSettle();
    // Every measured path is named, and every number is the exact byte count.
    expect(find.text('chat history'), findsOneWidget);
    expect(find.text('row spill'), findsOneWidget);
    expect(find.text('cache'), findsOneWidget);
    expect(find.text('app files'), findsOneWidget);
    expect(find.text('app cache'), findsOneWidget);
    // The composition names the entries the writers do not cover, by their own
    // names, and closes with the residual so the rows add up to the total.
    expect(find.text('rows-spill'), findsOneWidget);
    expect(find.text('debian-rootfs.tar.xz'), findsOneWidget);
    // The cache directory gets the same treatment: the entry inside it is named,
    // so a cache number that grows has something under it.
    expect(find.text('shot.png'), findsOneWidget);
    // Two residuals, one per composition: files and cache.
    expect(find.text('unattributed'), findsNWidgets(2));
    // The writer row, the directory row and the cache entry all carry the same
    // 9,000 B, and row spill appears both as a writer and as a top-level entry.
    expect(find.text('250 B'), findsNWidgets(2));
    expect(find.text('9,000 B (8.8 KB)'), findsNWidgets(3));
    expect(find.text('4,000 B (3.9 KB)'), findsOneWidget,
        reason: 'the rootfs archive is measured as its own top-level entry');
    expect(find.text('13,250 B (13 KB)'), findsOneWidget,
        reason: 'the total is files + cache');
    // The maintenance line is drawn from the loop's own status file, and with
    // no file it says the pass has not run rather than leaving a blank.
    expect(find.text('maintenance: the pass has not run on this device'),
        findsOneWidget);
    // No advice, no banner, no action: the instrument reports.
    expect(find.byType(TextButton), findsNothing);
    expect(find.textContaining('unhealthy'), findsNothing);
  });

  test('the composition closes on the files total, largest entry first',
      () async {
    final fs = FakeFs(
      dirs: {
        '/files': [
          file('/files/debian-rootfs.tar.xz'),
          dir('/files/debian-rootfs'),
          dir('/files/snapshots'),
          dir('/files/agent'),
        ],
        '/files/debian-rootfs': [file('/files/debian-rootfs/vmlinuz')],
        '/files/snapshots': [file('/files/snapshots/s1.json')],
        '/files/agent': [dir('/files/agent/sessions')],
        '/files/agent/sessions': [file('/files/agent/sessions/messages.jsonl')],
      },
      sizes: {
        '/files/debian-rootfs.tar.xz': 100,
        '/files/debian-rootfs/vmlinuz': 5000,
        '/files/snapshots/s1.json': 700,
        '/files/agent/sessions/messages.jsonl': 30,
      },
    );
    final u = await loadStorageUsage(
      r: _r,
        rpc: fs.rpc, filesDir: '/files', cacheDir: '/cache');
    expect(u.children.map((c) => c.label).toList(),
        ['debian-rootfs', 'snapshots', 'debian-rootfs.tar.xz', 'agent'],
        reason: 'largest first, and a top-level file is an entry like a dir');
    expect(u.children.first.bytes, 5000);
    expect(u.children.first.files, 1);
    expect(u.children.fold<int>(0, (s, c) => s + c.bytes), u.files.bytes,
        reason: 'the composition accounts for every byte of the total');
    expect(u.unattributed!.bytes, 0,
        reason: 'a residual of zero is the rows closing, and it is stated');
    expect(u.unattributed!.path, '/files');
  });

  test('formatBytes keeps the exact number and never rounds it away', () {
    expect(formatBytes(0), '0 B');
    expect(formatBytes(999), '999 B');
    expect(formatBytes(1024), '1,024 B (1.0 KB)');
    expect(formatBytes(6442450944), '6,442,450,944 B (6.0 GB)');
  });
}
