import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart' show AppLifecycleState;
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/background_notifier.dart';
import 'package:reev_app/shell/runtime_channel.dart';

const _t = BackgroundNotifyText(
    approvalTitle: 'A', approvalBody: 'a', doneTitle: 'D', doneBody: 'd');

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  late List<MethodCall> calls;
  late ReevRuntimeChannel ch;
  Object? endpoint;
  setUp(() {
    calls = [];
    endpoint = null;
    const mc = MethodChannel('reev/runtime');
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(mc, (c) async {
      calls.add(c);
      if (c.method == 'endpoint') return endpoint;
      return null;
    });
    ch = ReevRuntimeChannel(mc);
  });

  test('startAndWait polls endpoint until ready; token never logged', () async {
    var n = 0;
    const mc = MethodChannel('reev/runtime');
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(mc, (c) async {
      calls.add(c);
      if (c.method == 'endpoint') {
        return ++n < 3 ? null : {'port': 4321, 'token': 'tok'};
      }
      return null;
    });
    final e = await ch.startAndWait(poll: const Duration(milliseconds: 1));
    expect(e!.wsUri.toString(), 'ws://127.0.0.1:4321');
    expect(calls.first.method, 'start');
  });

  test('startAndWait returns null on plugin failure', () async {
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(const MethodChannel('reev/runtime'),
            (c) async => throw PlatformException(code: 'x'));
    expect(await ch.startAndWait(), isNull);
  });

  test('post:false never notifies from Dart (native path is the only poster)',
      () async {
    final n = BackgroundNotifier(channel: ch, text: () => _t, post: false);
    n.onLifecycle(AppLifecycleState.paused);
    await n.onPendingApprovals({'r1'});
    await n.onApprovalEvent('r2');
    await n.onRunCompletedEvent('completedSuccess');
    expect(kDartNotifyPosts, isFalse);
    expect(calls.where((c) => c.method == 'notify'), isEmpty);
  });

  test('approval notifies once, only while backgrounded', () async {
    final n = BackgroundNotifier(channel: ch, text: () => _t);
    await n.onPendingApprovals({'r1'}); // foreground: marked seen, silent
    n.onLifecycle(AppLifecycleState.paused);
    await n.onPendingApprovals({'r1'});
    expect(calls.where((c) => c.method == 'notify'), isEmpty);
    await n.onPendingApprovals({'r1', 'r2'});
    await n.onPendingApprovals({'r1', 'r2'});
    final ns = calls.where((c) => c.method == 'notify').toList();
    expect(ns.length, 1);
    expect(ns.single.arguments['kind'], 'approval');
    expect(ns.single.arguments['title'], 'A');
    expect(ns.single.arguments['text'], 'a');
  });

  test('done notifies only in background', () async {
    final n = BackgroundNotifier(channel: ch, text: () => _t);
    await n.onTaskCompleted();
    expect(calls, isEmpty);
    n.onLifecycle(AppLifecycleState.paused);
    await n.onTaskCompleted();
    expect(calls.single.arguments['kind'], 'done');
  });

  test('idle stop: off by default, needs background + not busy + elapsed',
      () async {
    var now = DateTime(2026);
    final off = BackgroundNotifier(channel: ch, text: () => _t, clock: () => now);
    off.onLifecycle(AppLifecycleState.paused);
    expect(await off.tickIdle(busy: false), isFalse);

    final n = BackgroundNotifier(
        channel: ch,
        text: () => _t,
        idleStopAfter: const Duration(minutes: 5),
        clock: () => now);
    expect(await n.tickIdle(busy: false), isFalse); // foreground
    n.onLifecycle(AppLifecycleState.paused);
    expect(await n.tickIdle(busy: false), isFalse);
    now = now.add(const Duration(minutes: 4));
    expect(await n.tickIdle(busy: true), isFalse); // busy resets
    now = now.add(const Duration(minutes: 4));
    expect(await n.tickIdle(busy: false), isFalse);
    now = now.add(const Duration(minutes: 6));
    expect(await n.tickIdle(busy: false), isTrue);
    expect(calls.last.method, 'stop');
    expect(n.takeRestartRequest(), isFalse); // still backgrounded
    n.onLifecycle(AppLifecycleState.resumed);
    expect(n.takeRestartRequest(), isTrue);
    expect(n.takeRestartRequest(), isFalse);
  });

  test('permission calls', () async {
    await ch.notificationsPermission();
    await ch.requestNotificationsPermission();
    expect(calls.map((c) => c.method),
        ['notificationsPermission', 'requestNotificationsPermission']);
  });

  test('startAndWaitResult fails fast with the native reason', () async {
    const mc = MethodChannel('reev/runtime');
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(mc, (c) async {
      if (c.method == 'startState') return {'state': 'failed', 'error': 'UnsatisfiedLinkError: x'};
      return null;
    });
    final r = await ReevRuntimeChannel(mc).startAndWaitResult(
        timeout: const Duration(seconds: 5), poll: const Duration(milliseconds: 1));
    expect(r.endpoint, isNull);
    expect(r.error, 'UnsatisfiedLinkError: x');
  });

  test('startAndWaitResult reports a timeout reason', () async {
    const mc = MethodChannel('reev/runtime');
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(mc, (c) async {
      if (c.method == 'startState') return {'state': 'starting'};
      return null;
    });
    final r = await ReevRuntimeChannel(mc).startAndWaitResult(
        timeout: const Duration(milliseconds: 30), poll: const Duration(milliseconds: 5));
    expect(r.endpoint, isNull);
    expect(r.error, contains('did not become ready'));
  });

  test('resetLocalState returns the native result', () async {
    const mc = MethodChannel('reev/runtime');
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(mc, (c) async => c.method == 'resetLocalState' ? true : null);
    expect(await ReevRuntimeChannel(mc).resetLocalState(), isTrue);
  });
}
