import 'package:flutter/widgets.dart';
import 'package:material_ui/material_ui.dart' show MaterialApp;
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart' show ReevButton, ReevSwitch;
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

/// Browser Use settings, both platforms, against the reference's own rules
/// (BrowserSettingsSection.tsx):
///
///   * "Enable built-in browser control" - present on every platform.
///   * "Import Chrome sign-in state" - present on every platform, action
///     disabled where the native import is unavailable (desktop-only), so the
///     row explains the feature and cannot be tapped.
///   * Security / "Ignore certificate errors" - rendered only when isDesktop.
///   * Browser data - the desktop-only notice on mobile, with the heading.
void main() {
  const phone = Size(390, 844);

  Widget browser(SettingsController c, {bool desktop = false}) => settingsApp(
    section: SettingsSectionId.browser,
    controller: c,
    env: SettingsEnv(isDesktop: desktop, isMac: desktop),
  );

  ReevButton buttonNamed(WidgetTester t, String label) =>
      t.widget<ReevButton>(find.widgetWithText(ReevButton, label));

  testWidgets('mobile keeps the plugin switch', (t) async {
    await pumpAt(t, browser(SettingsController.fixture()), phone);
    expect(find.text('Enable built-in browser control'), findsOneWidget);
    expect(find.byType(ReevSwitch), findsOneWidget);
  });

  testWidgets('mobile shows the import row with its action disabled', (
    t,
  ) async {
    final c = SettingsController.fixture()
      // Wired, as on desktop, to prove the disable comes from the platform
      // gate and not from a missing hook.
      ..onBrowserImport = () async => null;
    await pumpAt(t, browser(c), phone);
    expect(find.text('Import Chrome sign-in state'), findsOneWidget);
    final action = buttonNamed(t, 'Import browser data');
    expect(action.onPressed, isNull);
  });

  testWidgets('mobile has no certificate switch and no Security group', (
    t,
  ) async {
    await pumpAt(t, browser(SettingsController.fixture()), phone);
    expect(find.text('Security'), findsNothing);
    expect(find.text('Ignore certificate errors'), findsNothing);
  });

  testWidgets('mobile keeps the desktop-only notice over browser data', (
    t,
  ) async {
    await pumpAt(t, browser(SettingsController.fixture()), phone);
    expect(find.text('Browser data'), findsOneWidget);
    expect(
      find.text('Browser data can only be managed in the Reev desktop app.'),
      findsOneWidget,
    );
  });

  testWidgets('mobile shows no hub sentinel', (t) async {
    await pumpAt(t, browser(SettingsController.fixture()), phone);
    expect(find.textContaining('fault.'), findsNothing);
    expect(find.textContaining('service.unavailable'), findsNothing);
  });

  testWidgets('desktop keeps the certificate switch', (t) async {
    await pumpAt(t, browser(SettingsController.fixture(), desktop: true), phone);
    expect(find.text('Security'), findsOneWidget);
    expect(find.text('Ignore certificate errors'), findsOneWidget);
    // Plugin switch + certificate switch.
    expect(find.byType(ReevSwitch), findsNWidgets(2));
  });

  testWidgets('desktop import action is live when wired', (t) async {
    final c = SettingsController.fixture()..onBrowserImport = () async => null;
    await pumpAt(t, browser(c, desktop: true), phone);
    expect(buttonNamed(t, 'Import browser data').onPressed, isNotNull);
  });

  testWidgets('desktop import action is disabled when nothing is wired', (
    t,
  ) async {
    await pumpAt(t, browser(SettingsController.fixture(), desktop: true), phone);
    expect(buttonNamed(t, 'Import browser data').onPressed, isNull);
  });

  testWidgets('golden mobile 390 en dark', (t) async {
    await pumpAt(t, browser(SettingsController.fixture()), phone);
    await expectLater(
      find.byType(MaterialApp).first,
      matchesGoldenFile('goldens/browser_android_en_dark_390.png'),
    );
  });
}
