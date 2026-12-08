// The storage page has to be able to answer "what is growing" without a guess.
//
// It measured files/ and cache/ and their composition, all through the host
// rpc, which is rooted at the workspace and those two directories. Anything
// living beside them had no row at all - and the WebView's data directory is
// exactly that, which is the one place a browser cache can fill to gigabytes
// with nothing on the page to show it. This asserts the app root and its
// invisible children get measured.
import 'dart:io';

import 'dart:ui' show Locale;

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_app/shell/storage_io.dart';
import 'package:reev_app/shell/storage_usage.dart';

Future<Object?> _emptyRpc(String method, Map<String, dynamic> params) async => [];

void main() {
  late final ReevL10n _r;
  setUpAll(() async {
    _r = await ReevL10n.delegate.load(const Locale('en'));
  });

  test('the app root and the directories beside files/ and cache/ are measured', () async {
    final root = await Directory.systemTemp.createTemp('reev-app-root');
    addTearDown(() => root.delete(recursive: true));

    final files = Directory('${root.path}/files')..createSync();
    final cache = Directory('${root.path}/cache')..createSync();
    File('${files.path}/a.bin').writeAsBytesSync(List.filled(1000, 0));
    File('${cache.path}/b.bin').writeAsBytesSync(List.filled(2000, 0));
    // The WebView's own store, and another neighbour, both invisible to the rpc.
    final webview = Directory('${root.path}/app_webview/Default/HTTP Cache')
      ..createSync(recursive: true);
    File('${webview.path}/data_0').writeAsBytesSync(List.filled(5 * 1024 * 1024, 0));
    final db = Directory('${root.path}/databases')..createSync();
    File('${db.path}/x.db').writeAsBytesSync(List.filled(1024 * 1024, 0));

    final u = await loadStorageUsage(
      r: _r,
      rpc: _emptyRpc,
      filesDir: files.path,
      cacheDir: cache.path,
      appRootDir: root.path,
      measureAppRoot: measureAppRootIo,
    );

    expect(u.appRoot, isNotNull, reason: 'the app root gets a row');
    expect(u.appRoot!.bytes, greaterThanOrEqualTo(6 * 1024 * 1024 + 3000),
        reason: 'the total covers what the rpc cannot see');

    final names = u.appRootChildren.map((c) => c.label).toList();
    expect(names, contains('app_webview'));
    expect(names, contains('databases'));
    expect(names, isNot(contains('files')),
        reason: 'files/ already has its own row; counting it twice would make the page lie');
    expect(names, isNot(contains('cache')), reason: 'cache/ already has its own row');
    expect(names.first, 'app_webview',
        reason: 'largest first, so the row that matters is at the top');
    expect(u.appRootChildren.first.bytes, 5 * 1024 * 1024);
  });
}
