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

  // The store's behaviour test covers strings and taps, not layout, so these two
  // masters are the reference the Arabic layout is judged against. The locale
  // and direction assertions are not decoration: a golden cut from an English
  // render would match forever and say nothing about the Arabic, so each run
  // proves it rendered in the language and direction it claims first.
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
      final ctx = t.element(find.byType(MarketplaceScreen));
      expect(Directionality.of(ctx),
          l == 'ar' ? TextDirection.rtl : TextDirection.ltr,
          reason: 'the $l frame is not laid out in the direction it claims');
      expect(find.text(l == 'ar' ? 'تثبيت' : 'Install'), findsOneWidget,
          reason: 'the $l frame is not rendering $l strings');
      await expectLater(find.byType(MarketplaceScreen),
          matchesGoldenFile('goldens/marketplace_$l.png'));
    });
  }
}
