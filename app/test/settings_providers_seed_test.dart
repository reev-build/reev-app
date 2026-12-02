import 'support.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/screens/settings_screen.dart';
import 'package:reev_app/shell/provider_hub.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_settings/reev_settings.dart'
    show ProviderItem, ProviderStatus, SettingsSectionId;
import 'package:reev_app/shell/app_state.dart' show localeProvider;

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('model providers section seeds from an already-loaded list',
      (t) async {
    t.view.physicalSize = const Size(390 * 3, 844 * 3);
    t.view.devicePixelRatio = 3;
    addTearDown(t.view.reset);
    final container = ProviderContainer(overrides: [
      localeProvider.overrideWith((_) => const Locale('en')),
      providersListProvider.overrideWith((_) async => const [
            ProviderItem(
                id: 'p1',
                name: 'SeedCo',
                status: ProviderStatus.connected,
                models: ['m1'])
          ]),
      ...fakeTransportOverrides(),
    ]);
    addTearDown(container.dispose);
    // Resolve BEFORE the screen builds: the stale case (the listener only
    // fires on later changes).
    await container.read(providersListProvider.future);
    await t.pumpWidget(UncontrolledProviderScope(
      container: container,
      child: MaterialApp.router(
        theme: ReevTheme.zaiDark(),
        locale: const Locale('en'),
        supportedLocales: AppL10n.supportedLocales,
        localizationsDelegates: AppL10n.delegates,
        routerConfig: GoRouter(routes: [
          GoRoute(
              path: '/',
              builder: (_, _) => const Scaffold(body: SettingsScreen(
                  initialSection: SettingsSectionId.modelProvider))),
        ]),
      ),
    ));
    await t.pump();
    await t.pump(const Duration(milliseconds: 400));
    expect(find.text('SeedCo'), findsWidgets);
    expect(find.text('No providers yet. Use Add provider to connect one.'),
        findsNothing);
    expect(t.takeException(), isNull);
  });
}
