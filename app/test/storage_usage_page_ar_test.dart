// The storage page's row labels in Arabic.
//
// The labels are our own prose - "chat history", "row spill", "search index" -
// and the page draws them raw, so before this the Arabic build printed English
// rows inside an Arabic screen. No golden could see it: no ar master covers the
// page. Asserted on the drawn words, not on the key, so a build that falls back
// to the English literal fails here.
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

void main() {
  setUpAll(loadReevTestFonts);

  final dirs = <String, List<Map<String, Object?>>>{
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
    '/cache': [_dir('/cache/browser-shots')],
    '/cache/browser-shots': [_file('/cache/browser-shots/shot.png')],
  };

  Future<Object?> rpc(String method, Map<String, dynamic> params) async {
    final path = '${params['path']}';
    switch (method) {
      case 'host/file/readdir':
        final children = dirs[path];
        if (children == null) throw StateError('not found: $path');
        return children;
      case 'host/file/stat':
        return {'size': 10};
    }
    return null;
  }

  testWidgets('the storage rows read Arabic, not English', (t) async {
    final r = await ReevL10n.delegate.load(const Locale('ar'));
    final usage = await loadStorageUsage(
        r: r, rpc: rpc, filesDir: '/files', cacheDir: '/cache');

    // The builder itself: an English literal here is the defect, whatever the
    // page does with it.
    expect(usage.writers.map((e) => e.label).toList(), [
      r.storageLabelChatHistory,
      r.storageLabelRowSpill,
      r.storageLabelJobLogs,
      r.storageLabelSearchIndex,
      r.storageLabelCache,
    ]);
    expect(usage.files.label, r.storageLabelAppFiles);
    expect(usage.cache.label, r.storageLabelAppCache);

    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiDark(),
      locale: const Locale('ar'),
      supportedLocales: AppL10n.supportedLocales,
      localizationsDelegates: AppL10n.delegates,
      home: StorageUsagePage(load: () async => usage),
    ));
    await t.pump();
    await t.pump(const Duration(milliseconds: 100));

    // The drawn words.
    expect(find.text('سجل المحادثات'), findsOneWidget);
    expect(find.text('فهرس البحث'), findsOneWidget);
    expect(find.text('الذاكرة المؤقتة'), findsWidgets);
    expect(find.text('chat history'), findsNothing);
    expect(find.text('search index'), findsNothing);
    expect(find.text('row spill'), findsNothing);
  });
}
