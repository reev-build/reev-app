// The storage page's sentences in Arabic.
//
// Both are our own prose - a maintenance report and the line the page shows
// when the trim could not tell which files a message still uses - so both have
// to come from the catalog. An Arabic build that prints "maintenance: last run
// 5m ago" is the defect this file guards, and it is asserted on the drawn words
// rather than on a picture: a golden cut from a run that fell back to English
// compares equal to itself forever.
import 'dart:ui' show Locale;

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/storage_usage.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_test_support/testing.dart';

void main() {
  testWidgets('the maintenance line and the trim line are Arabic', (t) async {
    final l = await ReevL10n.delegate.load(const Locale('ar'));

    // A pass that folded the index, removed three snapshots and two attachment
    // copies, on a loop that has stopped looking: every branch of the sentence
    // in one render, plurals included.
    final status = MaintenanceStatus(
      startedMs: 1000,
      tickMs: 1000,
      intervalS: 600,
      runs: 1,
      lastRunMs: 1000 + 2 * 60 * 1000,
      ftsMaintained: true,
      snapshotsRemoved: 3,
      snapshotBytesFreed: 2048,
      transcriptBytesFreed: 4096,
      transcriptsTrimmed: 2,
      attachmentsRemoved: 2,
      attachmentsBytes: 4096,
      errors: const [],
    );
    final now = DateTime.fromMillisecondsSinceEpoch(1000 + 3 * 600 * 1000);
    final line = maintenanceLine(MaintenanceReadout(status: status), now, l);
    // ignore: avoid_print
    print('AR maintenance: $line');

    expect(line, contains('الصيانة:'));
    expect(line, contains('آخر تشغيل منذ 28 د'));
    expect(line, contains('طُوي فهرس البحث'));
    expect(line, contains('حُذفت 3 لقطات'));
    expect(line, contains('قُصّ أقدم مخرجات الأدوات في جلستين'));
    expect(line, contains('حُذفت نسختا مرفق'));
    expect(line, contains('آخر نظرة للحلقة'));

    final trim = l.storageCacheTrimUnverified;
    // ignore: avoid_print
    print('AR trim: $trim');
    expect(trim, contains('تعذّر تحديد الملفات'));

    await t.pumpWidget(Directionality(
      textDirection: TextDirection.rtl,
      child: Column(mainAxisSize: MainAxisSize.min, children: [
        Text(line),
        Text(trim),
      ]),
    ));
    // Byte units are a unit symbol, not prose; everything else has to be
    // Arabic.
    expectNoLatinProse(
      t,
      subject: find.byType(Column),
      allow: const {'KB', 'MB', 'GB'},
      reason: 'the storage sentences must be Arabic',
    );
  });
}
