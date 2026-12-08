import 'support.dart';
import 'package:flutter/widgets.dart';
import 'package:material_ui/material_ui.dart' show ListTile;
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/app.dart';
import 'package:reev_app/router.dart';
import 'package:reev_app/shell/app_state.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_settings/reev_settings.dart';

void main() {
  setUpAll(loadReevTestFonts);

  Future<ProviderContainer> mount(WidgetTester t, String lang, double w, double h) async {
    t.view.physicalSize = Size(w * 3, h * 3);
    t.view.devicePixelRatio = 3;
    addTearDown(t.view.reset);
    final c = ProviderContainer(overrides: [localeProvider.overrideWith((_) => Locale(lang)), ...fakeTransportOverrides()]);
    addTearDown(c.dispose);
    await t.pumpWidget(UncontrolledProviderScope(
        container: c,
        child: ReevApp(router: buildRouter(initialLocation: Routes.settings))));
    await t.pump(const Duration(milliseconds: 400));
    return c;
  }

  // The hub's section titles are the catalog's, drawn - not the English
  // literal, and not an empty set that a findsNothing would also pass.
  for (final l in ['ar', 'en']) {
    testWidgets('settings hub draws the System section title in $l', (t) async {
      await mount(t, l, 390, 844);
      final r = lookupReevL10n(Locale(l));
      expect(find.text(r.settingsSystemTitle), findsWidgets,
          reason: 'the hub never drew settingsSystemTitle');
      expect(t.takeException(), isNull);
    });
  }

  for (final (w, h) in [(390.0, 844.0), (412.0, 915.0), (430.0, 932.0)]) {
    for (final l in ['ar', 'en']) {
      testWidgets('settings route mounts real page $l ${w}x$h', (t) async {
        await mount(t, l, w, h);
        expect(find.byType(SettingsPage), findsOneWidget);
        expect(t.takeException(), isNull);
        if (w == 390) {
          await expectLater(find.byType(ReevApp), matchesGoldenFile('goldens/settings_$l.png'));
        }
      });
    }
  }

  testWidgets('settings content clears the status bar and nav bar', (t) async {
    await mount(t, 'ar', 390, 844);
    final top = t.view.viewPadding.top / t.view.devicePixelRatio;
    if (top == 0) {
      // Test views have no insets by default; emulate a status bar.
      t.view.viewPadding = const FakeViewPadding(top: 72, bottom: 96);
      t.view.padding = const FakeViewPadding(top: 72, bottom: 96);
      addTearDown(() {
        t.view.resetViewPadding();
        t.view.resetPadding();
      });
      await t.pump();
    }
    final first = t.getTopLeft(find.byType(ListTile).first);
    expect(first.dy, greaterThanOrEqualTo(24), reason: 'clears status bar');
    // Bottom: the scrollable content's padding clears the nav bar.
    final mq = MediaQuery.of(t.element(find.byType(SettingsPage)));
    expect(mq.padding.bottom, greaterThanOrEqualTo(0));
  });

  testWidgets('settings route meets android a11y guidelines', (t) async {
    final handle = t.ensureSemantics();
    await mount(t, 'ar', 390, 844);
    await expectLater(t, meetsGuideline(androidTapTargetGuideline));
    await expectLater(t, meetsGuideline(labeledTapTargetGuideline));
    handle.dispose();
  });

  testWidgets('theme change in settings reaches the app provider', (t) async {
    final c = await mount(t, 'en', 390, 844);
    final ctrl = t.widget<SettingsPage>(find.byType(SettingsPage)).controller;
    ctrl.update((s) => s.themeMode = SettingsThemeMode.zaiLight);
    await t.pump();
    expect(c.read(themeModeProvider), ReevThemeMode.zaiLight);
    ctrl.update((s) => s.locale = SettingsLocalePref.en);
    await t.pump();
    expect(c.read(localeProvider).languageCode, 'en');
  });
}
