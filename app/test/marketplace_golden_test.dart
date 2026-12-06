import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/screens/marketplace_screen.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';

final _overview = {
  'marketplaces': [
    {'id': 'zcode-official', 'name': 'Official', 'isOfficial': true, 'source': 'x'},
  ],
  'availablePlugins': [
    {
      'name': 'lint',
      'marketplace': 'zcode-official',
      'version': '1.0',
      'description': 'Lints code',
      'listing': {
        'displayName': 'Linter',
        'category': 'developer-tools',
        'author': 'Reev',
      },
    },
    {
      'name': 'docs',
      'marketplace': 'zcode-official',
      'description': 'Docs',
      'listing': {'category': 'productivity'},
    },
  ],
  'installedPlugins': [
    {
      'name': 'docs',
      'marketplace': 'zcode-official',
      'version': '2',
      'enabled': true,
      'updateStatus': 'update-available',
    },
  ],
};

void main() {
  setUpAll(loadReevTestFonts);

  // The marketplace is the one store surface with no visual master in either
  // language: its behaviour test covers strings and taps, not layout. These
  // two masters are the reference the Arabic layout gets judged against.
  for (final l in ['ar', 'en']) {
    testWidgets('marketplace at 390 wide ($l)', (t) async {
      t.view.physicalSize = const Size(390 * 3, 844 * 3);
      t.view.devicePixelRatio = 3;
      addTearDown(t.view.reset);
      await t.pumpWidget(ProviderScope(
        overrides: [
          hostRpcProvider.overrideWithValue((m, p) async {
            return m.endsWith('getOverview') ? _overview : {};
          }),
        ],
        child: MaterialApp(
          theme: ReevTheme.zaiDark(),
          locale: Locale(l),
          supportedLocales: AppL10n.supportedLocales,
          localizationsDelegates: AppL10n.delegates,
          debugShowCheckedModeBanner: false,
          home: const MarketplaceScreen(),
        ),
      ));
      await t.pumpAndSettle();
      expect(t.takeException(), isNull);
      await expectLater(find.byType(MarketplaceScreen),
          matchesGoldenFile('goldens/marketplace_$l.png'));
    });
  }
}
