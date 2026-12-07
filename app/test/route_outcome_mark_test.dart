import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/retry_stronger.dart';

/// `provider.routeOutcome` is an `FnChannel` (reev-protocol/src/services_backend.rs:10-21); the
/// engine reads its options from the first element of the argument array. The mark used to send a
/// bare object and was refused by the decoder, then dropped by the best-effort catch, so
/// "retry with a stronger model" never recorded the outcome it exists to record.
void main() {
  test('markRouteOutcome sends the mark as an argument array', () async {
    final sent = <List<Object?>>[];
    await markRouteOutcome((method, args) async {
      expect(method, 'host/provider.routeOutcome/mark');
      sent.add(args);
      return null;
    }, 'turn_7');
    expect(sent.single, [
      {'turnId': 'turn_7', 'event': 'retry_stronger'}
    ]);
  });

  test('a null transport is a no-op, not a throw', () async {
    await markRouteOutcome(null, 'turn_7');
  });
}
