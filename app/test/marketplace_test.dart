import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/screens/marketplace_screen.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_app/shell/marketplace_hub.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';

final _overview = {
  'marketplaces': [
    {'id': 'zcode-official', 'name': 'Official', 'isOfficial': true, 'source': 'x'},
  ],
  'availablePlugins': [
    {'name': 'lint', 'marketplace': 'zcode-official', 'version': '1.0', 'description': 'Lints code',
     'listing': {'displayName': 'Linter', 'category': 'developer-tools', 'author': 'Reev'}},
    {'name': 'docs', 'marketplace': 'zcode-official', 'description': 'Docs', 'listing': {'category': 'productivity'}},
    {'name': 'mine', 'marketplace': 'my-source', 'description': 'Personal one'},
  ],
  'installedPlugins': [
    {'name': 'docs', 'marketplace': 'zcode-official', 'version': '2', 'enabled': true, 'updateStatus': 'update-available'},
  ],
};

void main() {
  setUpAll(loadReevTestFonts);

  test('overview joins catalog and installed, segments by marketplace', () {
    final d = parsePluginStore(_overview);
    expect(d.items.length, 3);
    expect(d.items.firstWhere((p) => p.name == 'lint').displayName, 'Linter');
    expect(d.items.firstWhere((p) => p.name == 'docs').installed, isTrue);
    expect(isPublicMarketplace('my-source'), isFalse);
    expect(d.items.firstWhere((p) => p.name == 'docs').updatePending, isTrue);
    expect(d.items.firstWhere((p) => p.name == 'mine').official, isFalse);
    expect(d.marketplaces.single.official, isTrue);
  });

  for (final lang in ['en', 'ar']) {
    testWidgets('store lists, searches, installs ($lang)', (t) async {
      t.view.physicalSize = const Size(390 * 3, 844 * 3);
      t.view.devicePixelRatio = 3;
      addTearDown(t.view.reset);
      final calls = <String>[];
      await t.pumpWidget(ProviderScope(
        overrides: [
          hostRpcProvider.overrideWithValue((m, p) async {
            calls.add('$m $p');
            return m.endsWith('getOverview') ? _overview : {};
          }),
        ],
        child: MaterialApp(
          theme: ReevTheme.zaiDark(),
          locale: Locale(lang),
          supportedLocales: AppL10n.supportedLocales,
          localizationsDelegates: AppL10n.delegates,
          debugShowCheckedModeBanner: false,
          home: const MarketplaceScreen(),
        ),
      ));
      await t.pumpAndSettle();
      expect(find.text('Linter'), findsOneWidget);
      expect(find.byType(CircularProgressIndicator), findsNothing);
      await t.enterText(find.byType(TextField), 'lint');
      await t.pumpAndSettle();
      expect(find.text('Linter'), findsOneWidget);
      expect(find.text('docs'), findsNothing);
      // tap Install on the first not-installed card
      final install = lang == 'en' ? 'Install' : null;
      if (install != null) {
        await t.tap(find.text(install));
        await t.pumpAndSettle();
        expect(calls.any((c) => c.contains('installPlugin') && c.contains('lint')), isTrue);
      }
      expect(t.takeException(), isNull);
    });
  }

  testWidgets('sources sheet adds a marketplace; detail toggles enabled', (t) async {
    t.view.physicalSize = const Size(390 * 3, 844 * 3);
    t.view.devicePixelRatio = 3;
    addTearDown(t.view.reset);
    final calls = <String>[];
    await t.pumpWidget(ProviderScope(
      overrides: [
        hostRpcProvider.overrideWithValue((m, p) async {
          calls.add('$m $p');
          return m.endsWith('getOverview') ? _overview : {};
        }),
      ],
      child: MaterialApp(
        theme: ReevTheme.zaiDark(),
        locale: const Locale('en'),
        supportedLocales: AppL10n.supportedLocales,
        localizationsDelegates: AppL10n.delegates,
        home: const MarketplaceScreen(),
      ),
    ));
    await t.pumpAndSettle();
    await t.tap(find.byIcon(Icons.dns_outlined));
    await t.pumpAndSettle();
    await t.enterText(find.byType(TextField).last, 'owner/repo');
    await t.tap(find.text('Add marketplace'));
    await t.pumpAndSettle();
    expect(calls.any((c) => c.contains('addPluginMarketplace') && c.contains('owner/repo')), isTrue);
    await t.tapAt(const Offset(195, 20));
    await t.pumpAndSettle();
    await t.tap(find.text('docs'));
    await t.pumpAndSettle();
    await t.tap(find.byType(Switch));
    await t.pumpAndSettle();
    expect(calls.any((c) => c.contains('setPluginEnabled') && c.contains('docs@zcode-official')), isTrue);
    expect(t.takeException(), isNull);
  });
}
