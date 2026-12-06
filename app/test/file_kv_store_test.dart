import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/file_kv_store.dart';

/// One settings interaction writes a dozen keys in one synchronous block. Each
/// set used to encode the whole map and force it to disk, so a single change
/// cost a dozen full rewrites; the flush is coalesced now, and these tests pin
/// both halves: one write per burst, and the values still durable.
void main() {
  late Directory dir;
  late File file;
  setUp(() async {
    dir = await Directory.systemTemp.createTemp('kv');
    file = File('${dir.path}/reev_prefs.json');
  });
  tearDown(() => dir.delete(recursive: true));

  test('a burst of sets is one write, and the values survive a reopen', () async {
    final kv = await FileKvStore.open(file);
    final before = kv.writeCount;
    const keys = [
      'appearance.dark', 'appearance.light', 'appearance.mode',
      'appearance.fontSize', 'appearance.locale', 'followupMode',
      'reev.settings.prefs.v2', 'subagentMaxConcurrent', 'showReasoning',
      'notificationEnabled', 'browserControl', 'proxy', 'interfaceMode',
    ];
    for (final k in keys) {
      kv.setItem(k, 'v-$k');
    }
    await kv.flushed;
    expect(kv.writeCount - before, 1,
        reason: 'one interaction must not rewrite the file per key');

    final reopened = await FileKvStore.open(file);
    for (final k in keys) {
      expect(reopened.getItem(k), 'v-$k');
    }
    expect(jsonDecode(await file.readAsString()), isA<Map>());
  });

  test('separate bursts still reach the disk', () async {
    final kv = await FileKvStore.open(file);
    final before = kv.writeCount;
    kv.setItem('a', '1');
    await kv.flushed;
    kv.setItem('b', '2');
    await kv.flushed;
    expect(kv.writeCount - before, 2);
    expect((await FileKvStore.open(file)).getItem('b'), '2');
  });

  test('removeItem is coalesced too and the key stays gone', () async {
    final kv = await FileKvStore.open(file);
    kv.setItem('gone', 'x');
    await kv.flushed;
    final before = kv.writeCount;
    kv.removeItem('gone');
    kv.setItem('kept', 'y');
    await kv.flushed;
    expect(kv.writeCount - before, 1);
    final reopened = await FileKvStore.open(file);
    expect(reopened.getItem('gone'), isNull);
    expect(reopened.getItem('kept'), 'y');
  });
}
