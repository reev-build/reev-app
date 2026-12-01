import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(loadReevTestFonts);

  test('app bundle FontManifest has the package-prefixed families', () async {
    final m = json.decode(await rootBundle.loadString('FontManifest.json'))
        as List<dynamic>;
    final fams = m.map((e) => (e as Map)['family'] as String).toSet();
    expect(
        fams,
        containsAll([
          'packages/reev_design/Noto Sans',
          'packages/reev_design/Noto Sans Arabic',
          'packages/reev_design/Noto Kufi Arabic',
          'packages/reev_design/monospace',
        ]));
  });

  testWidgets('theme text resolves to the same prefixed family; no app font declaration', (tester) async {
    await tester.pumpWidget(MaterialApp(
        theme: ReevTheme.zaiLight(),
        home: const Scaffold(body: Text('hello مرحبا', key: Key('t')))));
    final ctx = tester.element(find.byKey(const Key('t')));
    final style = DefaultTextStyle.of(ctx).style.merge(Theme.of(ctx).textTheme.bodyMedium);
    expect(style.fontFamily, 'packages/reev_design/Noto Sans');
    expect(style.fontFamilyFallback, contains('packages/reev_design/Noto Sans Arabic'));
    expect(ctx.typography.monoBase.fontFamily, 'packages/reev_design/monospace');
  });
}
