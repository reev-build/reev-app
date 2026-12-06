// The open-state window is a user-visible promise: a long turn keeps the cards
// the reader opened. Shrinking the bound would silently start closing them, and
// the only symptom would be a card that shuts itself when you scroll back.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';

void main() {
  test('the open-state window keeps at least 200 cards', () {
    // A turn long enough to exceed this is a real turn, not a stress test.
    expect(OpenStateStore().capacity, greaterThanOrEqualTo(200));
  });

  test('the window evicts the least recently touched, not the newest', () {
    final store = OpenStateStore(capacity: 3);
    store.set('a', true);
    store.set('b', true);
    store.set('c', true);
    store.get('a'); // a is now the most recently touched
    store.set('d', true); // pushes out b, the least recently touched
    expect(store.get('a'), isTrue);
    expect(store.get('c'), isTrue);
    expect(store.get('d'), isTrue);
    expect(store.get('b'), isNull);
    expect(store.length, 3);
  });
}
