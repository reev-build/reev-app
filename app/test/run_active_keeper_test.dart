// The Android wake lock lives or dies by what Dart tells the service.
//
// Contract: setRunActive({active}) acquires on true, releases on false, and
// one acquire is capped at 20 minutes - so a long run needs a re-send at least
// every 10. Without this wiring the channel method is never called and a turn
// dies with the screen; without the heartbeat it dies 20 minutes in, which on
// a long agent run is the same thing later.
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/busy_aggregator.dart';
import 'package:reev_app/shell/run_active_keeper.dart';
import 'package:reev_app/shell/runtime_channel.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  late List<MethodCall> calls;

  setUp(() {
    calls = [];
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(const MethodChannel('reev/runtime'),
            (c) async {
      calls.add(c);
      return null;
    });
  });

  List<bool> runActiveCalls() => [
        for (final c in calls)
          if (c.method == 'setRunActive') (c.arguments as Map)['active'] as bool,
      ];

  test('a run acquires the lock, heartbeats while it lasts, and releases',
      () async {
    final k = RunActiveKeeper(
        channel: ReevRuntimeChannel(const MethodChannel('reev/runtime')),
        heartbeat: const Duration(milliseconds: 20));
    addTearDown(k.dispose);

    await k.setBusy(true);
    expect(runActiveCalls(), [true], reason: 'a run must take the lock');
    expect(k.heartbeating, isTrue);

    await Future<void>.delayed(const Duration(milliseconds: 70));
    expect(runActiveCalls().length, greaterThanOrEqualTo(3),
        reason: 'the 20 minute cap means the lock has to be re-taken');

    await k.setBusy(false);
    expect(runActiveCalls().last, isFalse, reason: 'idle must release');
    expect(k.heartbeating, isFalse, reason: 'idle must stop the heartbeat');

    final after = runActiveCalls().length;
    await Future<void>.delayed(const Duration(milliseconds: 50));
    expect(runActiveCalls().length, after, reason: 'no calls once idle');
  });

  test('idle sends nothing at all', () async {
    final k = RunActiveKeeper(
        channel: ReevRuntimeChannel(const MethodChannel('reev/runtime')),
        heartbeat: const Duration(milliseconds: 20));
    addTearDown(k.dispose);
    await k.setBusy(false);
    expect(runActiveCalls(), isEmpty);
    expect(k.heartbeating, isFalse);
  });

  test('repeating the same busy value neither re-sends nor re-arms', () async {
    final k = RunActiveKeeper(
        channel: ReevRuntimeChannel(const MethodChannel('reev/runtime')),
        heartbeat: const Duration(milliseconds: 20));
    addTearDown(k.dispose);
    await k.setBusy(true);
    final n = runActiveCalls().length;
    await k.setBusy(true);
    expect(runActiveCalls().length, n);
  });

  test('the app keeper follows the busy signal both ways', () async {
    final busy = StateProvider<bool>((_) => false);
    final container = ProviderContainer(overrides: [
      appBusyProvider.overrideWith((ref) => ref.watch(busy)),
    ]);
    addTearDown(container.dispose);
    final k = container.read(runActiveKeeperProvider);
    await Future<void>.delayed(Duration.zero);
    expect(runActiveCalls(), isEmpty, reason: 'nothing running at startup');

    container.read(busy.notifier).state = true;
    await Future<void>.delayed(const Duration(milliseconds: 10));
    expect(runActiveCalls(), [true]);

    container.read(busy.notifier).state = false;
    await Future<void>.delayed(const Duration(milliseconds: 10));
    expect(runActiveCalls(), [true, false]);
    expect(k.active, isFalse);
  });
}
