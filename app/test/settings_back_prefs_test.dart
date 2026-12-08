import 'support.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/app.dart';
import 'package:reev_app/router.dart';
import 'package:reev_app/shell/app_state.dart';
import 'package:reev_app/shell/settings_prefs.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_settings/reev_settings.dart';
import 'package:reev_state/reev_state.dart' show MemoryKvStore;

void main() {
  setUpAll(loadReevTestFonts);

  test('settings prefs round-trip, including browser control', () {
    final a = SettingsController()
      ..browserControlEnabled = true
      ..computerUseEnabled = true
      ..httpProxy = 'http://p:1'
      ..taskAutoDeleteDays = 9
      ..toolSearchMode = ToolSearchMode.off
      ..notificationSound = false;
    final kv = MemoryKvStore();
    saveSettingsPrefs(kv, a);
    final b = SettingsController();
    applySettingsPrefs(b, kv.getItem(settingsPrefsKey));
    expect(b.browserControlEnabled, isTrue);
    expect(b.computerUseEnabled, isTrue);
    expect(b.httpProxy, 'http://p:1');
    expect(b.taskAutoDeleteDays, 9);
    expect(b.toolSearchMode, ToolSearchMode.off);
    expect(b.notificationSound, isFalse);
    // Damaged blobs are ignored.
    final c = SettingsController();
    applySettingsPrefs(c, '{not json');
    applySettingsPrefs(c, '{"keepAwake":"yes","codeFontSize":"x"}');
    expect(c.keepAwake, isFalse);
    expect(c.codeFontSize, kCodeFontSizeDefault);
  });

  testWidgets('Back from a section returns to the hub, then leaves Settings',
      (t) async {
    t.view.physicalSize = const Size(390 * 3, 844 * 3);
    t.view.devicePixelRatio = 3;
    addTearDown(t.view.reset);
    final c = ProviderContainer(overrides: [
      localeProvider.overrideWith((_) => const Locale('en')),
      ...fakeTransportOverrides()
    ]);
    addTearDown(c.dispose);
    await t.pumpWidget(UncontrolledProviderScope(
        container: c,
        child: ReevApp(router: buildRouter(initialLocation: Routes.settings))));
    await t.pump(const Duration(milliseconds: 400));
    expect(find.byType(SettingsPage), findsOneWidget);
    await t.tap(find.text('Appearance').first);
    await t.pump(const Duration(milliseconds: 400));
    await t.binding.handlePopRoute();
    await t.pump(const Duration(milliseconds: 400));
    expect(find.byType(SettingsPage), findsOneWidget, reason: 'still in Settings');
    expect(find.text('Appearance'), findsWidgets);
    await t.binding.handlePopRoute();
    await t.pump(const Duration(milliseconds: 600));
    await t.pumpAndSettle(); // leaving Settings now slides out
    expect(find.byType(SettingsPage), findsNothing, reason: 'hub Back leaves');
  });
}
