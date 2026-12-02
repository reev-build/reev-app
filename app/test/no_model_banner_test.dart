import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/shell/no_model_banner.dart';
import 'package:reev_app/shell/provider_hub.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_settings/reev_settings.dart' show ProviderItem, ProviderStatus;

void main() {
  setUpAll(loadReevTestFonts);

  Future<void> mount(WidgetTester t, List<ProviderItem>? list, String lang,
      {double scale = 1}) async {
    t.view.physicalSize = const Size(390 * 3, 844 * 3);
    t.view.devicePixelRatio = 3;
    addTearDown(t.view.reset);
    await t.pumpWidget(ProviderScope(
      overrides: [providersListProvider.overrideWith((_) async => list)],
      child: MaterialApp.router(
        theme: ReevTheme.zaiDark(),
        locale: Locale(lang),
        supportedLocales: AppL10n.supportedLocales,
        localizationsDelegates: AppL10n.delegates,
        builder: (c, child) => MediaQuery(
            data: MediaQuery.of(c).copyWith(textScaler: TextScaler.linear(scale)),
            child: child!),
        routerConfig: GoRouter(routes: [
          GoRoute(path: '/', builder: (_, _) => const Scaffold(body: Align(alignment: Alignment.bottomCenter, child: NoModelBanner()))),
        ]),
      ),
    ));
    await t.pumpAndSettle();
  }

  testWidgets('shows when no provider has a model, en and ar at 2.0x', (t) async {
    for (final l in ['en', 'ar']) {
      await mount(t, const [], l, scale: 2);
      expect(find.byKey(const ValueKey('nomodel.banner')), findsOneWidget);
      expect(t.takeException(), isNull);
    }
  });

  testWidgets('hidden when a model exists or the hub is unreachable', (t) async {
    await mount(t, const [ProviderItem(id: 'p', name: 'P', status: ProviderStatus.connected, models: ['m'])], 'en');
    expect(find.byKey(const ValueKey('nomodel.banner')), findsNothing);
    await mount(t, null, 'en');
    expect(find.byKey(const ValueKey('nomodel.banner')), findsNothing);
  });
}
