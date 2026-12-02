import 'package:reev_state/src/ws/composer_commands.dart';
import 'package:test/test.dart';

void main() {
  group('wireClientAction (delta-39)', () {
    test('extracts the action from a clientAction ACK result', () {
      final ca = wireClientAction({
        'type': 'clientAction',
        'action': {'type': 'openReview', 'sessionId': 's1', 'focus': 'secrets'},
      });
      expect(ca, {'type': 'openReview', 'sessionId': 's1', 'focus': 'secrets'});
    });
    test('openModelPicker action passes through verbatim', () {
      final ca = wireClientAction({
        'type': 'clientAction',
        'action': {'type': 'openModelPicker', 'sessionId': 's1'},
      });
      expect(ca, {'type': 'openModelPicker', 'sessionId': 's1'});
    });
    test('null / ordinary result -> null', () {
      expect(wireClientAction(null), isNull);
      expect(wireClientAction({'ok': true}), isNull);
      expect(wireClientAction({'type': 'clientAction'}), isNull);
      expect(wireClientAction({'type': 'other', 'action': {}}), isNull);
      expect(wireClientAction('clientAction'), isNull);
    });
  });
}
