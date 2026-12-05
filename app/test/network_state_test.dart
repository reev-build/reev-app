import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/shell/network_state.dart';
import 'package:reev_design/reev_design.dart';

import 'network_fakes.dart';

/// Two event-loop turns: the notifier reads (async) and then subscribes.
Future<void> settle() async {
  await Future<void>.delayed(Duration.zero);
  await Future<void>.delayed(Duration.zero);
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  test('no plugin means unknown, and unknown never gates', () async {
    // No mock handler behind connectivity_plus: checkConnectivity throws and
    // the source must answer unknown instead of pretending to know.
    expect(await PlatformNetworkSource().read(), NetworkAvailability.unknown);
    expect(const NetworkState().isOffline, isFalse);
    expect(const NetworkState(availability: NetworkAvailability.online).isOffline,
        isFalse);
    expect(const NetworkState(availability: NetworkAvailability.offline).isOffline,
        isTrue);
  });

  test('a platform that answers unknown is never listened to', () async {
    // The seven shell tests that broke: with nothing behind the event
    // channel, activation reports MissingPluginException through FlutterError
    // and fails the test. The shell must not ask for the stream at all.
    final src = FakeNetworkSource(NetworkAvailability.unknown);
    final c = ProviderContainer(overrides: networkOverrides(src));
    addTearDown(c.dispose);
    c.read(networkStateProvider);
    await settle();
    expect(src.changesRequested, 0);
    expect(c.read(networkStateProvider).availability, NetworkAvailability.unknown);
    expect(c.read(networkStateProvider).isOffline, isFalse);
  });

  test('the provider follows the platform stream both ways', () async {
    final src = FakeNetworkSource(NetworkAvailability.online);
    final c = ProviderContainer(overrides: networkOverrides(src));
    addTearDown(c.dispose);
    c.read(networkStateProvider);
    await settle();
    expect(c.read(networkStateProvider).isOnline, isTrue);
    expect(src.changesRequested, 1, reason: 'listened once, not twice');

    src.setOffline();
    await settle();
    expect(c.read(networkStateProvider).isOffline, isTrue);

    src.setOnline();
    await settle();
    expect(c.read(networkStateProvider).isOnline, isTrue);
    expect(src.changesRequested, 1);
  });

  Future<void> mount(WidgetTester t, NetworkAvailability a, String lang) async {
    await t.pumpWidget(ProviderScope(
      overrides: networkOverrides(FakeNetworkSource(a)),
      child: MaterialApp(
        theme: ReevTheme.zaiDark(),
        locale: Locale(lang),
        supportedLocales: AppL10n.supportedLocales,
        localizationsDelegates: AppL10n.delegates,
        home: const Scaffold(body: OfflineStrip()),
      ),
    ));
    await t.pump();
    await t.pump();
  }

  testWidgets('the strip shows only while offline, in both languages', (t) async {
    for (final l in ['en', 'ar']) {
      await mount(t, NetworkAvailability.offline, l);
      expect(find.byKey(const Key('offline-strip')), findsOneWidget);
      expect(t.takeException(), isNull);

      await mount(t, NetworkAvailability.online, l);
      expect(find.byKey(const Key('offline-strip')), findsNothing);

      await mount(t, NetworkAvailability.unknown, l);
      expect(find.byKey(const Key('offline-strip')), findsNothing);
    }
  });
}
