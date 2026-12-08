import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart' show AppLifecycleState;
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/background_notifier.dart';
import 'package:reev_app/shell/runtime_channel.dart';
import 'package:reev_state/reev_state.dart' show MemoryKvStore;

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

  group('notification ask', () {
    late MemoryKvStore kv;
    late List<String> asked;
    setUp(() {
      kv = MemoryKvStore();
      asked = [];
    });

    void answer(
        {required bool already, required bool granted, bool throwsOnAsk = false}) {
      TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
          .setMockMethodCallHandler(const MethodChannel('reev/runtime'), (c) async {
        asked.add(c.method);
        if (c.method == 'notificationsPermission') return already;
        if (c.method == 'requestNotificationsPermission') {
          if (throwsOnAsk) throw PlatformException(code: 'x');
          return granted;
        }
        return null;
      });
    }

    test('records the answer after the ask returns, never while it is pending',
        () async {
      String? recordedWhileAsking = 'unset';
      TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
          .setMockMethodCallHandler(const MethodChannel('reev/runtime'), (c) async {
        asked.add(c.method);
        if (c.method == 'notificationsPermission') return false;
        if (c.method == 'requestNotificationsPermission') {
          recordedWhileAsking = kv.getItem(notifPromptedKey);
          return false;
        }
        return null;
      });
      final rec = await promptNotificationsOnce(kv: kv, ch: ch);
      expect(recordedWhileAsking, isNull,
          reason: 'the app must not claim it asked while the dialog is still up');
      expect(rec, notifDeniedRecord);
      expect(kv.getItem(notifPromptedKey), notifDeniedRecord);
      expect(asked, ['notificationsPermission', 'requestNotificationsPermission']);
    });

    test('a grant is recorded as granted, not as a bare "asked"', () async {
      answer(already: false, granted: true);
      expect(await promptNotificationsOnce(kv: kv, ch: ch), notifGrantedRecord);
      expect(kv.getItem(notifPromptedKey), notifGrantedRecord);
    });

    test('an ask that throws records nothing, so the next launch asks again',
        () async {
      answer(already: false, granted: false, throwsOnAsk: true);
      await expectLater(
          promptNotificationsOnce(kv: kv, ch: ch), throwsA(isA<PlatformException>()));
      expect(kv.getItem(notifPromptedKey), isNull);
    });

    test('a permission already granted asks nothing and records nothing',
        () async {
      answer(already: true, granted: true);
      expect(await promptNotificationsOnce(kv: kv, ch: ch), isNull);
      expect(asked, ['notificationsPermission']);
      expect(kv.getItem(notifPromptedKey), isNull);
    });

    test('an existing record - the old "1" included - means no ask at all',
        () async {
      kv.setItem(notifPromptedKey, '1');
      answer(already: false, granted: false);
      expect(await promptNotificationsOnce(kv: kv, ch: ch), isNull);
      expect(asked, isEmpty);
      expect(kv.getItem(notifPromptedKey), '1',
          reason: 'an old record is left as it is, not rewritten');
    });
  });
}
