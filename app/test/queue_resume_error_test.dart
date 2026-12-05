// A rejected resume must tell the user, not raise into the void. The queue
// banner's Resume awaits setAutoDrainFn; before this, a transport refusal
// escaped as an unhandled async error and the queue simply stayed paused.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/screens/state_session_controller.dart';
import 'package:reev_state/reev_state.dart' as rs;

void main() {
  test('a rejected resume reaches the error channel, not the zone', () async {
    final errors = <Object>[];
    final c = StateSessionController(
      sessionId: 's1',
      loadOlderFn: () async {},
      stopFn: () async {},
      commandErrorFn: errors.add,
      setAutoDrainFn: (autoDrain, baseRevision) async {
        expect(autoDrain, isTrue);
        throw rs.TransportError(rs.TransportErrorKind.other, 'rejected');
      },
    );
    await c.resumeQueue();
    expect(errors, hasLength(1));
    expect(errors.single, isA<rs.TransportError>());
  });

  test('a resume with no transport is a no-op', () async {
    final errors = <Object>[];
    final c = StateSessionController(
        sessionId: 's1',
        loadOlderFn: () async {},
        stopFn: () async {},
        commandErrorFn: errors.add);
    await c.resumeQueue();
    expect(errors, isEmpty);
  });
}
