// The storage page's two sentences in Arabic.
//
// Both are our own prose - a maintenance report and a cache summary - so both
// have to come from the catalog. An Arabic build that prints "maintenance: last
// run 5m ago" is the defect this file guards, and it is asserted on the drawn
// words rather than on a picture: a golden cut from a run that fell back to
// English compares equal to itself forever.
import 'dart:ui' show Locale;

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/cache_prune.dart';
import 'package:reev_app/shell/storage_usage.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_test_support/testing.dart';

void main() {
  testWidgets('the maintenance line and the cache summary are Arabic',
      (t) async {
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
    expect(line, contains('حُذفت نسختا مرفق'));
    expect(line, contains('آخر نظرة للحلقة'));

    final summary = cachePruneSummary(
      const CachePruneResult(
        beforeBytes: 3 * 1024 * 1024,
        afterBytes: 2 * 1024 * 1024,
        deletedFiles: 4,
        freedBytes: 2100 * 1024,
        keptReferenced: 1,
        keptRecent: 2,
        failedDeletes: 1,
        capBytes: 1024 * 1024,
      ),
      l,
    );
    // ignore: avoid_print
    print('AR cache: $summary');

    expect(summary, contains('الذاكرة المؤقتة'));
    expect(summary, contains('أُفرغ'));
    expect(summary, contains('ملف واحد ما زال مستخدمًا في رسالة'));
    expect(summary, contains('ملفان كُتبا خلال آخر 10 دقائق'));
    expect(summary, contains('تعذّر حذف ملف واحد.'));
    expect(summary, contains('لا يزال فوق الحد'));

    await t.pumpWidget(Directionality(
      textDirection: TextDirection.rtl,
      child: Column(mainAxisSize: MainAxisSize.min, children: [
        Text(line),
        Text(summary),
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
