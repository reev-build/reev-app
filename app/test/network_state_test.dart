import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/shell/network_state.dart';
import 'package:reev_design/reev_design.dart';

class FakeSource implements NetworkSource {
  FakeSource(this.initial);
  final NetworkAvailability initial;
  final _c = StreamController<NetworkAvailability>.broadcast();

  void emit(NetworkAvailability a) => _c.add(a);

  @override
  Future<NetworkAvailability> read() async => initial;

  @override
  Stream<NetworkAvailability> get changes => _c.stream;
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  test('no plugin means unknown, and unknown never gates', () async {
    // No mock handler for connectivity_plus: checkConnectivity throws and the
    // source must answer unknown instead of pretending to know.
    expect(await PlatformNetworkSource().read(), NetworkAvailability.unknown);
    expect(const NetworkState().isOffline, isFalse);
    expect(const NetworkState(availability: NetworkAvailability.online).isOffline,
        isFalse);
    expect(const NetworkState(availability: NetworkAvailability.offline).isOffline,
        isTrue);
  });

  test('the provider follows the platform stream both ways', () async {
    final src = FakeSource(NetworkAvailability.online);
    final c = ProviderContainer(
        overrides: [networkSourceProvider.overrideWithValue(src)]);
    addTearDown(c.dispose);
    expect(c.read(networkStateProvider).isOnline, isTrue);

    src.emit(NetworkAvailability.offline);
    await Future<void>.delayed(Duration.zero);
    expect(c.read(networkStateProvider).isOffline, isTrue);

    src.emit(NetworkAvailability.online);
    await Future<void>.delayed(Duration.zero);
    expect(c.read(networkStateProvider).isOnline, isTrue);
  });

  Future<void> mount(WidgetTester t, NetworkAvailability a, String lang) async {
    await t.pumpWidget(ProviderScope(
      overrides: [networkSourceProvider.overrideWithValue(FakeSource(a))],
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
