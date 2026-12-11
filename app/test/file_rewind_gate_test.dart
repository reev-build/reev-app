// The turn header is the only source for whether a rewind may be offered, and the host's
// "no rewinder" fault is its own refusal. Both are read strictly: a guess here draws a
// control the wire never promised.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/screens/file_rewind.dart';
import 'package:reev_state/reev_state.dart';

void main() {
  test('a header that does not claim canRewindFiles draws nothing', () {
    expect(
      fileRewindAvailabilityFor(
          claimed: false, files: 3, reverted: false, running: false),
      isNull,
      reason: 'a turn with changes but no claim is not rewindable',
    );
    expect(
      fileRewindAvailabilityFor(
          claimed: false, files: 0, reverted: false, running: false),
      isNull,
      reason: 'and a turn with nothing to rewind is not offered a reason, it draws nothing',
    );
  });

  test('a header that claims it offers the entry', () {
    final a = fileRewindAvailabilityFor(
        claimed: true, files: 2, reverted: false, running: false);
    expect(a, isNotNull);
    expect(a!.enabled, isTrue);
  });

  test('a store that never opened is its own refusal, not the unsafe one', () {
    final unavailable =
        fileRewindRefusalFor('fault.command.blocked.fileRewindUnavailable');
    final unsafe = fileRewindRefusalFor('fault.command.blocked.fileRewindUnsafe');
    expect(unavailable, FileRewindRefusal.unavailable);
    expect(unsafe, FileRewindRefusal.other);
    expect(unavailable, isNot(unsafe),
        reason: 'one code for both is the defect this pair exists to end');
  });
}
