import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/screens/state_session_controller.dart';

/// The spending hard stop reaches the session as a banner on both engine
/// events that carry it: turn.failed (error.message) and session.updated
/// kind model_error. Other failures, including the unattended-automation
/// "budget exceeded: N tokens" message (space, no underscore), do not match.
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
      budgetExceededTextFn: () => 'Spending budget reached',
    );
  });
  tearDown(() async {
    c.dispose();
    await events.close();
  });

  const stopMsg = 'daily usd budget reached (5.2 of 5); approve to continue';

  test('turn.failed with the budget message raises one localized error banner', () async {
    events.add((name: 'turn.failed', payload: {
      'error': {'type': 'execution_error', 'message': 'model error (budget_exceeded): $stopMsg'},
    }));
    await Future<void>.delayed(Duration.zero);
    final b = c.state.value.banners.single;
    expect(b.id, 'budget_exceeded');
    expect(b.message, 'Spending budget reached');
    expect(b.isError, isTrue);
  });

  test('session.updated model_error: by detail.kind and by message, one banner for both events', () async {
    events.add((name: 'session.updated', payload: {
      'kind': 'model_error',
      'detail': {'kind': 'budget_exceeded', 'message': stopMsg},
    }));
    events.add((name: 'turn.failed', payload: {
      'error': {'message': 'model error (budget_exceeded): $stopMsg'},
    }));
    await Future<void>.delayed(Duration.zero);
    expect(c.state.value.banners, hasLength(1));
  });

  test('automation budget message and other failures do not raise it', () async {
    events.add((name: 'turn.failed', payload: {
      'error': {'message': 'budget exceeded: 5000 tokens'},
    }));
    events.add((name: 'turn.failed', payload: {
      'error': {'message': 'model error (network): timeout'},
    }));
    await Future<void>.delayed(Duration.zero);
    expect(c.state.value.banners, isEmpty);
  });
}
