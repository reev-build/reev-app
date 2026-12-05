import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' show MaterialApp, TextButton;
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/screens/storage_usage_page.dart';
import 'package:reev_app/shell/storage_usage.dart';
import 'package:reev_design/reev_design.dart';

/// A virtual filesystem behind the two host RPCs the walk uses. `dirs` maps a
/// directory path to its children; `sizes` maps a file path to its byte size.
class FakeFs {
  FakeFs({required this.dirs, required this.sizes, this.failDirs = const {}});

  final Map<String, List<Map<String, Object?>>> dirs;
  final Map<String, int> sizes;
  final Set<String> failDirs;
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
      case 'host/file/stat':
        statCalls++;
        final size = sizes[path];
        if (size == null) throw StateError('not found: $path');
        return {'path': path, 'size': size, 'type': 'file'};
      default:
        throw StateError('unexpected method $method');
    }
  }
}

Map<String, Object?> file(String path) => {'path': path, 'type': 'file'};
Map<String, Object?> dir(String path) => {'path': path, 'type': 'directory'};

void main() {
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
        rpc: fs.rpc, filesDir: '/files', cacheDir: '/cache');
    expect(u.writers.every((w) => w.bytes == 0), isTrue);
    expect(u.totalBytes, 0);
    expect(u.partial, isFalse);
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
        rpc: fs.rpc, filesDir: '/deep/0', cacheDir: '/cache');
    expect(u.files.bytes, lessThanOrEqualTo(storageWalkDepth));
    expect(u.partial, isFalse);
  });


  testWidgets('the page renders one row per path with the exact byte count',
      (t) async {
    final fs = FakeFs(
      dirs: {
        '/files': [file('/files/rows-spill/rows-spill.jsonl')],
        '/files/rows-spill': [file('/files/rows-spill/rows-spill.jsonl')],
        '/cache': [file('/cache/shot.png')],
      },
      sizes: {
        '/files/rows-spill/rows-spill.jsonl': 250,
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
    // The writer row and the directory total both carry the number: 250 B for
    // row spill inside app files, 9,000 B for the cache directory.
    expect(find.text('250 B'), findsNWidgets(2));
    expect(find.text('9,000 B (8.8 KB)'), findsNWidgets(2));
    expect(find.text('9,250 B (9.0 KB)'), findsOneWidget,
        reason: 'the total is files + cache');
    // No advice, no banner, no action: the instrument reports.
    expect(find.byType(TextButton), findsNothing);
    expect(find.textContaining('unhealthy'), findsNothing);
  });

  test('formatBytes keeps the exact number and never rounds it away', () {
    expect(formatBytes(0), '0 B');
    expect(formatBytes(999), '999 B');
    expect(formatBytes(1024), '1,024 B (1.0 KB)');
    expect(formatBytes(6442450944), '6,442,450,944 B (6.0 GB)');
  });
}
