// A second tap on the same rating answers `duplicate`, and that is success:
// the assistant feedback pair keeps its lit state instead of reverting.
import 'package:test/test.dart';
import 'package:reev_state/reev_state.dart';

void main() {
  test('duplicate is admitted, a refusal is not', () {
    expect(CommandAckResult('c', 'accepted', 1).isAdmitted, isTrue);
    expect(CommandAckResult('c', 'duplicate', 1).isAdmitted, isTrue);
    expect(CommandAckResult('c', 'rejected', 1).isAdmitted, isFalse);
    expect(CommandAckResult('c', 'stale', 1).isAdmitted, isFalse);
  });
}
