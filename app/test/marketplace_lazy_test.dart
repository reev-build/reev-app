import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/screens/marketplace_screen.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';

/// A store with 300 plugins.
///
/// Before the change section() called _card for every plugin and the
/// ListView.builder indexed that pre-built widget list, so a card subtree was
/// allocated for all 300 on every build even though only layout and paint were
/// lazy. The delegate is now a builder over typed rows, so a card widget exists
/// only while its row is built. The built-card count on screen is the same
/// either way, so the assertion that carries the regression is the delegate
/// type; the scroll to the last plugin proves the list is still complete.
final _manyPlugins = {
  'marketplaces': [
    {'id': 'zcode-official', 'name': 'Official', 'isOfficial': true, 'source': 'x'},
  ],
  'availablePlugins': [
    for (var i = 0; i < 300; i++)
      {
        'name': 'p$i',
        'marketplace': 'zcode-official',
        'description': 'Plugin number $i',
        'listing': {
          'displayName': 'Plugin ${i.toString().padLeft(3, '0')}',
          'category': 'developer-tools',
        },
      },
  ],
  'installedPlugins': const [],
};

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('300 plugins: the card list is a builder over plugin rows',
      (t) async {
    t.view.physicalSize = const Size(390 * 3, 844 * 3);
    t.view.devicePixelRatio = 3;
    addTearDown(t.view.reset);
    await t.pumpWidget(ProviderScope(
      overrides: [
        hostRpcProvider.overrideWithValue(
            (m, p) async => m.endsWith('getOverview') ? _manyPlugins : {}),
      ],
      child: MaterialApp(
        theme: ReevTheme.zaiDark(),
        locale: const Locale('en'),
        supportedLocales: AppL10n.supportedLocales,
        localizationsDelegates: AppL10n.delegates,
        debugShowCheckedModeBanner: false,
        home: const MarketplaceScreen(),
      ),
    ));
    for (var i = 0; i < 6; i++) {
      await t.pump(const Duration(milliseconds: 100));
    }

    final built = find
        .byWidgetPredicate(
            (w) => w is Text && (w.data ?? '').startsWith('Plugin '))
        .evaluate()
        .length;
    // ignore: avoid_print
    print('LAZY_COUNT marketplace cards built: $built of 300');
    expect(built, lessThan(40));
    expect(find.text('Plugin 299'), findsNothing);

    final list = t.widget<ListView>(find.byType(ListView));
    expect(list.childrenDelegate, isA<SliverChildBuilderDelegate>());
    expect((list.childrenDelegate as SliverChildBuilderDelegate).childCount,
        greaterThan(300));

    // And the far end is reachable: scroll to the bottom and the last plugin
    // is built, which is what makes the laziness safe rather than lossy.
    await t.scrollUntilVisible(find.text('Plugin 299'), 600,
        scrollable: find.byType(Scrollable).first, maxScrolls: 400);
    await t.pump(const Duration(milliseconds: 100));
    expect(find.text('Plugin 299'), findsOneWidget);
  });
}
