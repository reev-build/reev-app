import 'package:reev_state/reev_state.dart';
import 'package:riverpod/riverpod.dart';
import 'package:test/test.dart';

ProviderContainer box(MemoryKvStore kv, [FakeClock? c]) => ProviderContainer(overrides: [
      kvStoreProvider.overrideWithValue(kv),
      clockProvider.overrideWithValue(c ?? FakeClock()),
    ]);

void main() {
  group('PrefsRepository', () {
    test('tolerant reads: corrupt json -> null/default, never throws', () {
      final kv = MemoryKvStore()..setItem('a', '{not json');
      final p = PrefsRepository(kv);
      expect(p.getJsonMap('a'), isNull);
      expect(p.getJsonList('a'), isNull);
      expect(p.getInt('a'), isNull);
      expect(p.getBool('a', or: true), isTrue);
      expect(p.getStringSet('a'), isEmpty);
    });
    test('write failure is swallowed and reported', () {
      Object? err;
      final p = PrefsRepository(ThrowingKvStore(), onWriteError: (k, e) => err = e);
      expect(p.setString('k', 'v'), isFalse);
      expect(err, isNotNull);
    });
    test('client id is stable per install', () {
      final kv = MemoryKvStore();
      final a = PrefsRepository(kv).clientId();
      expect(PrefsRepository(kv).clientId(), a);
      expect(kv.getItem(PrefsKeys.v4ClientId), a);
    });
    test('web key names are preserved byte-for-byte', () {
      expect(PrefsKeys.theme, 'zcode-theme');
      expect(PrefsKeys.v4PendingCommands, 'zcode-v4-pending-commands:v1');
      expect(PrefsKeys.globalNotice, 'zcode:global-notice:v1');
      expect(PrefsKeys.taskSnapshotCache, 'zcode-task-snapshot-cache:v1');
      expect(PrefsKeys.workflowRunAcknowledged, 'zcode-workflow-run-acknowledged');
    });
  });

  group('settingsProvider', () {
    test('defaults', () {
      final c = box(MemoryKvStore());
      final s = c.read(settingsProvider);
      expect(s.theme, ThemeSetting.system);
      expect(s.locale, isNull);
      expect(s.uiFontSizePx, 14);
      expect(s.notificationsEnabled, isTrue);
    });
    test('persist and reload across containers (app restart)', () {
      final kv = MemoryKvStore();
      final c1 = box(kv);
      final n = c1.read(settingsProvider.notifier);
      n.setTheme(ThemeSetting.dark);
      n.setLocale('ar');
      n.setUiFontSizePx(17);
      n.setPerformanceMode(true);
      n.setNotifications(enabled: false, sound: false);
      n.setInterfaceMode(InterfaceMode.simple);
      n.setSidebarWidth(280);
      c1.dispose();
      final s = box(kv).read(settingsProvider);
      expect(s.theme, ThemeSetting.dark);
      expect(s.locale, 'ar');
      expect(s.uiFontSizePx, 17);
      expect(s.performanceMode, isTrue);
      expect(s.notificationsEnabled, isFalse);
      expect(s.notificationSound, isFalse);
      expect(s.interfaceMode, InterfaceMode.simple);
      expect(s.sidebarWidthPx, 280);
    });
    test('uses the exact web localStorage keys', () {
      final kv = MemoryKvStore();
      final n = box(kv).read(settingsProvider.notifier);
      n.setTheme(ThemeSetting.light);
      n.setLocale('en');
      expect(kv.getItem('zcode-theme'), 'light');
      expect(kv.getItem('zcode-locale-preference'), 'en');
    });
    test('no Chinese: zh from old data falls back to system; setLocale(zh) rejected', () {
      final kv = MemoryKvStore()..setItem('zcode-locale-preference', 'zh-CN');
      final c = box(kv);
      expect(c.read(settingsProvider).locale, isNull);
      c.read(settingsProvider.notifier).setLocale('zh');
      expect(c.read(settingsProvider).locale, isNull);
      expect(normalizeLocale('ar-EG'), 'ar');
      expect(normalizeLocale('EN_us'), 'en');
      expect(normalizeLocale('fr'), isNull);
    });
    test('font size clamped on read and write; garbage tolerated', () {
      final kv = MemoryKvStore()..setItem('zcode-ui-font-size-px', '99');
      final c = box(kv);
      expect(c.read(settingsProvider).uiFontSizePx, maxUiFontPx);
      c.read(settingsProvider.notifier).setUiFontSizePx(2);
      expect(c.read(settingsProvider).uiFontSizePx, minUiFontPx);
      kv.setItem('zcode-ui-font-size-px', 'abc');
      expect(box(kv).read(settingsProvider).uiFontSizePx, 14);
      kv.setItem('zcode-theme', 'purple');
      expect(box(kv).read(settingsProvider).theme, ThemeSetting.system);
    });
    test('setLocale(null) clears the stored preference', () {
      final kv = MemoryKvStore();
      final c = box(kv);
      c.read(settingsProvider.notifier).setLocale('ar');
      c.read(settingsProvider.notifier).setLocale(null);
      expect(kv.getItem('zcode-locale-preference'), isNull);
    });
  });

  group('notices', () {
    GlobalNotice n(String id, {String key = 'k', int? exp, int? cooldown, bool latest = true}) =>
        GlobalNotice(noticeId: id, dedupeKey: key, type: 't', expiresAt: exp, cooldownMs: cooldown, latestOnly: latest);
    test('publish -> visible; dismiss with cooldown hides until cooldown AND republish', () {
      final clock = FakeClock();
      final c = box(MemoryKvStore(), clock);
      final nn = c.read(noticesProvider.notifier);
      nn.publish(n('a', cooldown: 1000));
      expect(nn.visible?.noticeId, 'a');
      nn.dismiss('a');
      expect(nn.visible, isNull);
      clock.advance(const Duration(seconds: 2));
      expect(nn.visible, isNull, reason: 'needs fresh publish after dismissal');
      nn.publish(n('b', cooldown: 1000));
      expect(nn.visible?.noticeId, 'b');
    });
    test('publish during cooldown stays hidden', () {
      final clock = FakeClock();
      final nn = box(MemoryKvStore(), clock).read(noticesProvider.notifier);
      nn.publish(n('a', cooldown: 10000));
      nn.dismiss('a');
      nn.publish(n('b', cooldown: 10000));
      expect(nn.visible, isNull);
      clock.advance(const Duration(seconds: 11));
      // web semantics: a notice published inside the cooldown stays hidden
      // until the NEXT publish after the cooldown
      expect(nn.visible, isNull);
      nn.publish(n('c', cooldown: 10000));
      expect(nn.visible?.noticeId, 'c');
    });
    test('expiry', () {
      final clock = FakeClock();
      final nn = box(MemoryKvStore(), clock).read(noticesProvider.notifier);
      nn.publish(n('a', exp: 500));
      expect(nn.visible, isNotNull);
      clock.advance(const Duration(milliseconds: 500));
      expect(nn.visible, isNull);
    });
    test('memory policy is not stored as latest; persistence survives restart', () {
      final kv = MemoryKvStore();
      final nn = box(kv).read(noticesProvider.notifier);
      nn.publish(n('m', latest: false));
      expect(nn.visible, isNull);
      nn.publish(n('p'));
      final nn2 = box(kv).read(noticesProvider.notifier);
      expect(nn2.visible?.noticeId, 'p');
    });
    test('legacy mock highspeed card dropped on load; corrupt storage -> empty', () {
      final kv = MemoryKvStore();
      final nn = box(kv).read(noticesProvider.notifier);
      nn.publish(GlobalNotice(noticeId: 'x', dedupeKey: 'h', type: 'highspeed-share', payload: {'cardId': 'hsc_mock_1'}));
      expect(box(kv).read(noticesProvider.notifier).visible, isNull);
      kv.setItem('zcode:global-notice:v1', '{{{');
      expect(box(kv).read(noticesProvider.notifier).visible, isNull);
    });
  });

  group('dialog queue', () {
    test('serial queue; confirm/cancel resolve futures in order', () async {
      final c = box(MemoryKvStore());
      final q = c.read(dialogQueueProvider.notifier);
      final f1 = q.requestConfirmation(const DialogRequest(title: 'one'));
      final f2 = q.requestChoice(const DialogRequest(title: 'two'));
      expect(c.read(dialogQueueProvider).current!.title, 'one');
      expect(c.read(dialogQueueProvider).waiting, 1);
      q.settle(DialogChoice.confirm);
      expect(await f1, isTrue);
      expect(c.read(dialogQueueProvider).current!.title, 'two');
      q.settle(DialogChoice.cancel);
      expect(await f2, DialogChoice.cancel);
      expect(c.read(dialogQueueProvider).current, isNull);
    });
    test('required acknowledgement cannot be dismissed', () async {
      final c = box(MemoryKvStore());
      final q = c.read(dialogQueueProvider.notifier);
      final f = q.requestChoice(const DialogRequest(title: 'must', requiredAcknowledgement: true));
      q.settle(DialogChoice.dismiss);
      q.settle(DialogChoice.cancel);
      expect(c.read(dialogQueueProvider).current, isNotNull);
      q.settle(DialogChoice.confirm);
      expect(await f, DialogChoice.confirm);
    });
    test('same intent coalesces as dismiss', () async {
      final q = box(MemoryKvStore()).read(dialogQueueProvider.notifier);
      q.requestChoice(const DialogRequest(title: 'a', intent: 'delete'));
      expect(await q.requestChoice(const DialogRequest(title: 'b', intent: 'delete')), DialogChoice.dismiss);
    });
  });

  group('connection health', () {
    test('3 failures = degraded, success resets', () {
      final c = box(MemoryKvStore());
      final h = c.read(connectionHealthProvider.notifier);
      expect(h.recordFailure(), isFalse);
      expect(h.recordFailure(), isFalse);
      expect(c.read(connectionHealthProvider).status, ConnectionStatus.ok);
      expect(h.recordFailure(), isTrue);
      expect(c.read(connectionHealthProvider).status, ConnectionStatus.degraded);
      h.recordSuccess();
      expect(c.read(connectionHealthProvider).status, ConnectionStatus.ok);
      expect(c.read(connectionHealthProvider).consecutiveFailures, 0);
    });
    test('force reconnect after 90s degraded', () {
      final clock = FakeClock();
      final c = box(MemoryKvStore(), clock);
      final h = c.read(connectionHealthProvider.notifier);
      for (var i = 0; i < 3; i++) {
        h.recordFailure();
      }
      expect(h.shouldForceReconnect, isFalse);
      clock.advance(const Duration(seconds: 90));
      expect(h.shouldForceReconnect, isTrue);
    });
    test('transient errors toast once per 12s window', () {
      final clock = FakeClock();
      final h = box(MemoryKvStore(), clock).read(connectionHealthProvider.notifier);
      expect(h.shouldSuppressTransientError('fault.websocket.connectionClosed'), isFalse);
      expect(h.shouldSuppressTransientError('fault.websocket.connectionClosed'), isTrue);
      expect(h.shouldSuppressTransientError('some other error'), isFalse);
      clock.advance(const Duration(seconds: 12));
      expect(h.shouldSuppressTransientError('fault.websocket.connectionClosed'), isFalse);
    });
  });

  group('pending commands ledger', () {
    test('add/settle/forSession and cap', () {
      final l = PendingCommandsLedger(PrefsRepository(MemoryKvStore()));
      l.add('c1', 's1', 'sendText', 1);
      l.add('c2', 's2', 'sendText', 2);
      expect(l.forSession('s1').single['commandId'], 'c1');
      l.settle('c1');
      expect(l.read().length, 1);
      for (var i = 0; i < 300; i++) {
        l.add('x$i', 's', 't', i);
      }
      expect(l.read().length, PendingCommandsLedger.maxEntries);
    });
  });

  group('workflow ack', () {
    test('persists and caps', () {
      final kv = MemoryKvStore();
      final c = box(kv);
      final n = c.read(workflowRunAckProvider.notifier);
      n.acknowledge('r1');
      n.acknowledge('r1');
      expect(box(kv).read(workflowRunAckProvider), {'r1'});
      for (var i = 0; i < 600; i++) {
        n.acknowledge('x$i');
      }
      expect(c.read(workflowRunAckProvider).length, WorkflowRunAckNotifier.maxIds);
    });
  });
}
