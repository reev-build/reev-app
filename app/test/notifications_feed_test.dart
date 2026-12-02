import 'dart:async';

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart' show AppLifecycleState;
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/background_notifier.dart';
import 'package:reev_app/shell/notifications_feed.dart';
import 'package:reev_app/shell/runtime_channel.dart';
import 'package:reev_state/reev_state.dart' as rs;

const _t = BackgroundNotifyText(
    approvalTitle: 'A', approvalBody: 'a', doneTitle: 'D', doneBody: 'd');

rs.ReevEvent _ev(String event, Map<String, Object?> data) => rs.ReevEvent(
    'host/event', {'channel': 'notifications', 'event': event, 'data': data});

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  test('subscribes on start and on every return to ready; routes events', () async {
    final calls = <String>[];
    final ev = StreamController<rs.ReevEvent>();
    final st = StreamController<rs.ReevConnectionState>();
    RunCompleted? rc;
    ApprovalNeeded? an;
    final f = NotificationsFeed(
      rpc: (m, p) async {
        calls.add('$m ${p['channels']}');
        return null;
      },
      events: ev.stream,
      connectionStates: st.stream,
      onRunCompleted: (e) => rc = e,
      onApprovalNeeded: (e) => an = e,
    );
    expect(await f.subscribe(), isTrue);
    st.add(rs.ReevConnectionState.ready);
    await Future<void>.delayed(Duration.zero);
    expect(calls, ['host/_subscribe [notifications]', 'host/_subscribe [notifications]']);
    ev.add(_ev('runCompleted',
        {'sessionId': 's1', 'phase': 'completedSuccess', 'title': 'T'}));
    ev.add(_ev('approvalNeeded', {'sessionId': 's1', 'interactionId': 'i1'}));
    ev.add(rs.ReevEvent('host/event', {'channel': 'terminal', 'event': 'x', 'data': {}}));
    await Future<void>.delayed(Duration.zero);
    expect(rc!.phase, 'completedSuccess');
    expect(an!.interactionId, 'i1');
    await f.dispose();
  });

  test('approval event and pending list notify once; interrupted is silent', () async {
    final calls = <MethodCall>[];
    const mc = MethodChannel('reev/runtime');
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(mc, (c) async {
      calls.add(c);
      return null;
    });
    final n = BackgroundNotifier(channel: ReevRuntimeChannel(mc), text: () => _t);
    n.onLifecycle(AppLifecycleState.paused);
    await n.onApprovalEvent('i1');
    await n.onPendingApprovals({'i1'});
    await n.onApprovalEvent('i1');
    expect(calls.where((c) => c.method == 'notify').length, 1);
    await n.onRunCompletedEvent('completedInterrupted');
    expect(calls.where((c) => c.method == 'notify').length, 1);
    await n.onRunCompletedEvent('error');
    expect(calls.where((c) => c.method == 'notify').length, 2);
  });
}
