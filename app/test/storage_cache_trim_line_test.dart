import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/screens/storage_usage_page.dart';
import 'package:reev_app/shell/cache_prune.dart';
import 'package:reev_app/shell/storage_usage.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';

/// The storage page is the only place a user can see what the boot prune did.
/// These assert the two states that must never be confused: "could not tell
/// which files a message still uses, so nothing was trimmed" and "ran, nothing
/// to clean". Saying the second for the first is the silent-success shape the
/// pruner's fail-safe exists to avoid.
StorageUsage _usage() => const StorageUsage(
      writers: [],
      files: StorageEntry(
          label: 'files', path: '/f', bytes: 1024, files: 2, partial: false),
      cache: StorageEntry(
          label: 'cache', path: '/c', bytes: 2048, files: 3, partial: false),
    );

CachePruneResult _result({int deleted = 3, int freed = 5 << 20}) =>
    CachePruneResult(
      beforeBytes: 261 << 20,
      afterBytes: (261 << 20) - freed,
      deletedFiles: deleted,
      freedBytes: freed,
      keptReferenced: 0,
      keptRecent: 0,
      failedDeletes: 0,
      capBytes: cacheCapBytes,
    );

Widget _page() => MaterialApp(
      theme: ReevTheme.zaiDark(),
      supportedLocales: const [Locale('en')],
      localizationsDelegates: const [
        ...ReevL10n.localizationsDelegates,
        ...GlobalMaterialLocalizations.delegates,
      ],
      home: StorageUsagePage(load: () async => _usage()),
    );

void main() {
  setUp(() {
    lastCachePrune.value = null;
    lastCachePruneUnverified.value = false;
  });
  tearDown(() {
    lastCachePrune.value = null;
    lastCachePruneUnverified.value = false;
  });

  testWidgets('a prune that could not tell says so, and never says clean',
      (t) async {
    lastCachePruneUnverified.value = true;
    await t.pumpWidget(_page());
    await t.pumpAndSettle();

    expect(
        find.text('Could not tell which files a message still uses, so nothing '
            'was trimmed.'),
        findsOneWidget);
    expect(find.text('Nothing to clean'), findsNothing);
  });

  testWidgets('a prune that ran and found nothing says nothing to clean',
      (t) async {
    lastCachePrune.value = _result(deleted: 0, freed: 0);
    await t.pumpWidget(_page());
    await t.pumpAndSettle();

    expect(find.text('Nothing to clean'), findsOneWidget);
    expect(find.textContaining('Could not tell'), findsNothing);
  });

  testWidgets('a prune that trimmed shows the before and after', (t) async {
    lastCachePrune.value = _result();
    await t.pumpWidget(_page());
    await t.pumpAndSettle();

    final line = t.widget<Text>(find.byKey(const ValueKey('storage.cacheTrim')));
    expect(line.data, contains('→'));
    expect(find.text('Nothing to clean'), findsNothing);
  });

  testWidgets('before the pruner has run the page makes no claim', (t) async {
    await t.pumpWidget(_page());
    await t.pumpAndSettle();

    expect(find.byKey(const ValueKey('storage.cacheTrim')), findsNothing);
    expect(find.text('Nothing to clean'), findsNothing);
  });
}
