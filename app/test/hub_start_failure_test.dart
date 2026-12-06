import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/bootstrap.dart';
import 'package:reev_app/main.dart' show startEmbeddedHub;
import 'package:reev_app/shell/app_state.dart' show AppearanceKeys;
import 'package:reev_app/shell/connection_store.dart';
import 'package:reev_app/shell/runtime_channel.dart';
import 'package:reev_app/shell/runtime_status.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_state/reev_state.dart';

import 'support.dart';

/// The hub-failure cases of the first-frame work, each as its own kind: never
/// came up (timedOut), came up wrong (failed), could not be started (platform),
/// no plugin (pluginMissing). Written without a Flutter toolchain: unverified
/// until the dart gate runs it.
void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(loadReevTestFonts);
  const mc = MethodChannel('reev/runtime');
  final messenger =
      TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;

  /// Native side with a clock: `endpoint` appears at [endpointAfter], `startState`
  /// reports `failed` from [failAfter]. Null means never.
  void native({
    Duration? endpointAfter,
    Duration? failAfter,
    String failure = 'boom',
    Object? startThrows,
  }) {
    final t0 = DateTime.now();
    bool past(Duration? d) => d != null && DateTime.now().difference(t0) >= d;
    messenger.setMockMethodCallHandler(mc, (c) async {
      switch (c.method) {
        case 'start':
          if (startThrows != null) throw startThrows;
          return null;
        case 'endpoint':
          return past(endpointAfter) ? {'port': 4242, 'token': 'tok'} : null;
        case 'startState':
          return {
            'state': past(failAfter) ? 'failed' : 'starting',
            'error': past(failAfter) ? failure : null,
            'stoppedByUser': false,
          };
      }
      return null;
    });
  }

  tearDown(() {
    messenger.setMockMethodCallHandler(mc, null);
    embeddedStartError.value = null;
    embeddedStartFailure.value = null;
  });

  Future<RuntimeStartResult> run({int timeoutMs = 400}) =>
      ReevRuntimeChannel(mc).startAndWaitResult(
          timeout: Duration(milliseconds: timeoutMs),
          poll: const Duration(milliseconds: 10));

  test('hub never ready: timedOut, no endpoint, reason names the wait', () async {
    native();
    final r = await run();
    expect(r.endpoint, isNull);
    expect(r.failure, HubStartFailure.timedOut);
    expect(r.error, contains('did not become ready'));
  });

  // Backgrounded mid-boot. The two directions are the point: time spent away
  // must not count against the boot, and time spent waiting in front of the user
  // must still end in a real timeout.
  test('a boot the user backgrounds does not spend its budget while away',
      () async {
    native(endpointAfter: const Duration(milliseconds: 300));
    final r = await ReevRuntimeChannel(mc).startAndWaitResult(
      // 100 ms of budget, 300 ms of wall clock, all of it backgrounded.
      timeout: const Duration(milliseconds: 100),
      poll: const Duration(milliseconds: 10),
      isForeground: () => false,
    );
    expect(r.endpoint, isNotNull,
        reason: 'backgrounded time is not the boot spending its budget');
    expect(r.failure, isNull);
  });

  test('a hub that never comes up in the foreground still times out',
      () async {
    native();
    final r = await ReevRuntimeChannel(mc).startAndWaitResult(
      timeout: const Duration(milliseconds: 100),
      poll: const Duration(milliseconds: 10),
      isForeground: () => true,
    );
    expect(r.endpoint, isNull);
    expect(r.failure, HubStartFailure.timedOut);
    expect(r.error, contains('did not become ready'));
  });

  test('native failure before the first poll: failed, with the native reason',
      () async {
    native(failAfter: Duration.zero, failure: 'no space');
    final r = await run();
    expect(r.failure, HubStartFailure.failed);
    expect(r.error, 'no space');
  });

  for (final ms in [100, 250]) {
    test('native failure ${ms}ms in: failed, returned before the timeout',
        () async {
      native(failAfter: Duration(milliseconds: ms), failure: 'late');
      final sw = Stopwatch()..start();
      final r = await run(timeoutMs: 2000);
      expect(r.failure, HubStartFailure.failed);
      expect(r.error, 'late');
      expect(sw.elapsedMilliseconds, lessThan(1500),
          reason: 'a recorded failure must not wait out the timeout');
    });
  }

  test('service refused (START_FAILED): platform kind keeps code and message',
      () async {
    native(startThrows: PlatformException(code: 'START_FAILED', message: 'fgs'));
    final r = await run();
    expect(r.failure, HubStartFailure.platform);
    expect(r.error, 'START_FAILED: fgs');
  });

  test('no plugin: pluginMissing', () async {
    messenger.setMockMethodCallHandler(mc, null);
    final r = await run();
    expect(r.failure, HubStartFailure.pluginMissing);
  });

  test('endpoint arrives: no failure kind', () async {
    native(endpointAfter: const Duration(milliseconds: 50));
    final r = await run();
    expect(r.endpoint?.port, 4242);
    expect(r.failure, isNull);
    expect(r.error, isNull);
  });

  test('startEmbeddedHub records text and kind on failure, clears both on success',
      () async {
    native(failAfter: Duration.zero, failure: 'boom');
    final channel = ReevRuntimeChannel(mc);
    expect(
        await startEmbeddedHub('c1', runtime: channel, embeddedSupported: true),
        isNull);
    expect(embeddedStartError.value, 'boom');
    expect(embeddedStartFailure.value, HubStartFailure.failed);

    native(endpointAfter: Duration.zero);
    final c =
        await startEmbeddedHub('c1', runtime: channel, embeddedSupported: true);
    expect(c, isNotNull);
    expect(embeddedStartError.value, isNull);
    expect(embeddedStartFailure.value, isNull);
  });

  Future<void> panel(WidgetTester t, String? savedLocale) async {
    final kv = MemoryKvStore();
    if (savedLocale != null) kv.setItem(AppearanceKeys.locale, savedLocale);
    embeddedStartError.value = 'hub did not become ready within 20s';
    await t.pumpWidget(ReevBootstrap(
      repo: ConnectionRepository(kv),
      envFactory: (c) => ConnectedEnv(
          overrides: fakeTransportOverrides(),
          listWorkspaces: () async => throw StateError('unused')),
      embeddedStarter: () async => null,
      embeddedReset: () async => true,
    ));
    for (var i = 0; i < 4; i++) {
      await t.pump(const Duration(milliseconds: 100));
    }
  }

  testWidgets('failure panel is in the saved language: English', (t) async {
    await panel(t, 'en');
    expect(find.text('The local engine could not start.'), findsOneWidget);
  });

  testWidgets('failure panel is in the saved language: Arabic', (t) async {
    await panel(t, 'ar');
    expect(find.text('تعذّر تشغيل المحرك المحلي.'), findsOneWidget);
  });

  testWidgets('no saved language: the app default (Arabic) as before', (t) async {
    await panel(t, null);
    expect(find.text('تعذّر تشغيل المحرك المحلي.'), findsOneWidget);
  });
}
