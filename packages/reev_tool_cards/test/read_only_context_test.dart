import 'package:flutter_test/flutter_test.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';

void main() {
  test('read-only host withholds the open-child-session action', () {
    void open(String id) {}
    final ro = ToolContext(readOnly: true, openChildSession: open);
    expect(ro.openChildSessionIfAllowed, isNull);
    expect(ro.readOnly, isTrue);
  });

  test('default host keeps the action and the flag off', () {
    void open(String id) {}
    const plain = ToolContext();
    expect(plain.readOnly, isFalse);
    expect(plain.openChildSessionIfAllowed, isNull); // nothing wired
    final wired = ToolContext(openChildSession: open);
    expect(wired.openChildSessionIfAllowed, isNotNull);
  });
}
