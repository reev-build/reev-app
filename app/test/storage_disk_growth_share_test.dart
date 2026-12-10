// The growth document leaves the phone the way the writer wrote it.
//
// Two facts are asserted here, and both are the point of the action rather than
// its plumbing: a document that is absent or empty is never shared, and what is
// shared is the path the writer wrote, so the recipient gets the ledger's own
// numbers and not a reader's summary of them. The third is the sentence the
// person sees when there is nothing to send yet, because a share that silently
// does nothing is indistinguishable from a share that worked.
import 'dart:ui' show Locale;

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/screens/storage_usage_page.dart';
import 'package:reev_app/shell/storage_usage.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_test_support/testing.dart';

Map<String, Object?> _file(String path) => {'path': path, 'type': 'file'};
Map<String, Object?> _dir(String path) => {'path': path, 'type': 'directory'};

final _dirs = <String, List<Map<String, Object?>>>{
  '/files': [
    _dir('/files/agent'),
    _dir('/files/rows-spill'),
    _dir('/files/exec'),
    _dir('/files/search'),
  ],
  '/files/agent': [_dir('/files/agent/sessions')],
  '/files/agent/sessions': [_file('/files/agent/sessions/messages.jsonl')],
  '/files/rows-spill': [_file('/files/rows-spill/rows-spill.jsonl')],
  '/files/exec': [_file('/files/exec/job-1.log')],
  '/files/search': [_file('/files/search/index.bin')],
  '/cache': [],
};

Future<Object?> _rpc(String method, Map<String, dynamic> params) async {
  final path = '${params['path']}';
  switch (method) {
    case 'host/file/readdir':
      final children = _dirs[path];
      if (children == null) throw StateError('not found: $path');
      return children;
    case 'host/file/stat':
      return {'size': 10};
  }
  return null;
}

Future<StorageUsage> _usage() async {
  final r = await ReevL10n.delegate.load(const Locale('en'));
  return loadStorageUsage(
      r: r, rpc: _rpc, filesDir: '/files', cacheDir: '/cache');
}

void main() {
  setUpAll(loadReevTestFonts);

  test('a document that is not there is not shared', () async {
    final shared = <String>[];
    final out = await shareDiskGrowth(
      rpc: (method, params) async => throw StateError('not found'),
      filesDir: '/files',
      share: (path) async {
        shared.add(path);
        return true;
      },
    );
    expect(out, DiskGrowthShare.absent);
    expect(shared, isEmpty);
  });

  test('a document with no bytes in it is not shared', () async {
    final shared = <String>[];
    final out = await shareDiskGrowth(
      rpc: (method, params) async => {'size': 0},
      filesDir: '/files',
      share: (path) async {
        shared.add(path);
        return true;
      },
    );
    expect(out, DiskGrowthShare.absent);
    expect(shared, isEmpty, reason: 'a half-written document parses as nothing');
  });

  test('what is shared is the path the ledger wrote', () async {
    final shared = <String>[];
    final out = await shareDiskGrowth(
      rpc: (method, params) async => {'size': 1288},
      filesDir: '/files',
      share: (path) async {
        shared.add(path);
        return true;
      },
    );
    expect(out, DiskGrowthShare.shared);
    expect(shared, ['/files/disk-growth.json']);
  });

  test('a platform that cannot take the file says so instead of claiming success', () async {
    final out = await shareDiskGrowth(
      rpc: (method, params) async => {'size': 1288},
      filesDir: '/files',
      share: (path) async => false,
    );
    expect(out, DiskGrowthShare.failed);
  });

  testWidgets('the action says nothing is recorded yet rather than sharing nothing',
      (t) async {
    final usage = await _usage();
    final r = await ReevL10n.delegate.load(const Locale('en'));
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiDark(),
      locale: const Locale('en'),
      supportedLocales: AppL10n.supportedLocales,
      localizationsDelegates: AppL10n.delegates,
      home: StorageUsagePage(
        load: () async => usage,
        shareGrowth: () async => DiskGrowthShare.absent,
      ),
    ));
    await t.pump();
    await t.pump(const Duration(milliseconds: 100));

    await t.tap(find.byIcon(Icons.ios_share));
    await t.pump();
    await t.pump(const Duration(milliseconds: 300));

    expect(find.text(r.resourceManagerStorageIdle), findsOneWidget);
  });

  testWidgets('a page with no platform share offers no action', (t) async {
    final usage = await _usage();
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiDark(),
      locale: const Locale('en'),
      supportedLocales: AppL10n.supportedLocales,
      localizationsDelegates: AppL10n.delegates,
      home: StorageUsagePage(load: () async => usage),
    ));
    await t.pump();
    await t.pump(const Duration(milliseconds: 100));

    expect(find.byIcon(Icons.ios_share), findsNothing);
  });
}
