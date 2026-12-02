import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/screens/state_session_controller.dart';
import 'package:reev_state/reev_state.dart' as rs;

/// Engine banner wiring: session.updated payload.kind context_cleared |
/// history_context carries payload.detail.banner
/// {id, level, code, text:{ar,en}, params, dismissible}.
void main() {
  late StreamController<({String name, Object? payload})> events;
  late StateSessionController c;

  setUp(() {
    events = StreamController<({String name, Object? payload})>();
    c = StateSessionController(
      sessionId: 's1',
      loadOlderFn: () async {},
      stopFn: () async {},
      events: events.stream,
    );
  });
  tearDown(() async {
    c.dispose();
    await events.close();
  });

  Map<String, Object?> payload(String kind, Map<String, Object?> banner) =>
      {
        'kind': kind,
        'detail': {'banner': banner},
      };

  test('context_cleared banner renders Arabic text, info kind, icon dismiss', () async {
    events.add((name: 'session.updated', payload: payload('context_cleared', {
      'id': 'b1',
      'level': 'info',
      'code': 'context_cleared',
      'text': {'ar': 'تم مسح السياق', 'en': 'Context cleared'},
      'dismissible': true,
    })));
    await Future<void>.delayed(Duration.zero);
    final banners = c.state.value.banners;
    expect(banners, hasLength(1));
    final b = banners.single;
    expect(b.id, 'b1');
    expect(b.message, 'تم مسح السياق');
    expect(b.isError, isFalse);
    expect(b.dismissible, isTrue);
    expect(b.iconDismiss, isTrue);
  });

  test('params interpolate into the Arabic text', () async {
    events.add((name: 'session.updated', payload: payload('history_context', {
      'id': 'b2',
      'level': 'warning',
      'text': {'ar': 'تم استخدام {percent}%', 'en': '{percent}% used'},
      'params': {'percent': 80},
      'dismissible': false,
    })));
    await Future<void>.delayed(Duration.zero);
    final b = c.state.value.banners.single;
    expect(b.message, 'تم استخدام 80%');
    expect(b.dismissible, isFalse);
    expect(b.isError, isFalse); // only level error maps to destructive
  });

  test('level error maps to the destructive banner kind', () async {
    events.add((name: 'session.updated', payload: payload('context_cleared', {
      'id': 'b3',
      'level': 'error',
      'text': {'ar': 'خطأ', 'en': 'Error'},
      'dismissible': true,
    })));
    await Future<void>.delayed(Duration.zero);
    expect(c.state.value.banners.single.isError, isTrue);
  });

  test('unrelated kinds and malformed payloads are ignored', () async {
    events.add((name: 'session.updated', payload: payload('other_kind', {
      'id': 'x',
      'text': {'ar': 'لا'},
    })));
    events.add((name: 'session.updated', payload: {'kind': 'context_cleared'}));
    events.add((name: 'gen-ui.onStateChanged', payload: const {}));
    await Future<void>.delayed(Duration.zero);
    expect(c.state.value.banners, isEmpty);
  });

  test('dismissBanner removes the engine banner; banners survive rebuilds', () async {
    events.add((name: 'session.updated', payload: payload('context_cleared', {
      'id': 'b4',
      'level': 'info',
      'text': {'ar': 'تم مسح السياق'},
      'dismissible': true,
    })));
    await Future<void>.delayed(Duration.zero);
    expect(c.state.value.banners, hasLength(1));
    // A conversation-state rebuild keeps the engine banner.
    c.update(rs.ConversationState(
      status: rs.ConversationStatus.live,
      snapshot: rs.ConversationSnapshot(seq: 1, rest: const {}),
    ));
    expect(c.state.value.banners, hasLength(1));
    c.dismissBanner('b4');
    expect(c.state.value.banners, isEmpty);
    // Dismissal persists across further rebuilds.
    c.update(rs.ConversationState(
      status: rs.ConversationStatus.live,
      snapshot: rs.ConversationSnapshot(seq: 2, rest: const {}),
    ));
    expect(c.state.value.banners, isEmpty);
    // Dismissing an unknown id is a no-op.
    c.dismissBanner('nope');
  });

  test('reconnect delegates to the transport retry hook', () async {
    var calls = 0;
    final cc = StateSessionController(
      sessionId: 's1',
      loadOlderFn: () async {},
      stopFn: () async {},
      reconnectFn: () async {
        calls++;
      },
    );
    await cc.reconnect();
    expect(calls, 1);
    cc.dispose();
    // Without a hook (fixtures/tests) reconnect is a safe no-op.
    final bare = StateSessionController(
        sessionId: 's1', loadOlderFn: () async {}, stopFn: () async {});
    await bare.reconnect();
    bare.dispose();
  });
}
