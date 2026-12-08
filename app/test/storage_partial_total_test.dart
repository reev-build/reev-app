import 'package:flutter/widgets.dart';
import 'package:flutter_localizations/flutter_localizations.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' show MaterialApp;
import 'package:reev_app/screens/storage_usage_page.dart';
import 'package:reev_app/shell/storage_usage.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';

StorageEntry _entry(String label, String path,
        {int bytes = 0, bool partial = false}) =>
    StorageEntry(label: label, path: path, bytes: bytes, files: 0, partial: partial);

Widget _page(StorageUsage u) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      supportedLocales: const [Locale('en')],
      localizationsDelegates: const [
        ...ReevL10n.localizationsDelegates,
        ...GlobalMaterialLocalizations.delegates,
      ],
      home: StorageUsagePage(load: () async => u),
    );

/// A read that failed is not a read that measured zero. The row-level "≥" only
/// helps if the number it prefixes is not repeated below as an exact total.
void main() {
  testWidgets('a total that could not be fully measured is drawn as a bound',
      (t) async {
    final u = StorageUsage(
      writers: const [],
      files: _entry('app files', '/files', bytes: 1024, partial: true),
      cache: _entry('app cache', '/cache', bytes: 1024),
    );
    await t.pumpWidget(_page(u));
    await t.pump();
    await t.pump(const Duration(milliseconds: 50));
    expect(find.text('≥ ${formatBytes(2048)}'), findsOneWidget,
        reason: 'the total is a lower bound when part of the walk failed');
  });

  testWidgets('a total that was measured in full carries no bound', (t) async {
    final u = StorageUsage(
      writers: const [],
      files: _entry('app files', '/files', bytes: 1024),
      cache: _entry('app cache', '/cache', bytes: 1024),
    );
    await t.pumpWidget(_page(u));
    await t.pump();
    await t.pump(const Duration(milliseconds: 50));
    expect(find.text(formatBytes(2048)), findsOneWidget);
    expect(find.textContaining('≥ '), findsNothing);
  });
}
