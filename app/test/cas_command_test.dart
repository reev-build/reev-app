// A CAS command that comes back stale is retried once with the revision the hub
// decided at, because the person cannot act on a lost race, and surfacing it as
// an error was how a live session looked like an unsupported command.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/cas_command.dart';
import 'package:reev_state/reev_state.dart';

CommandAckResult ack(String status, int rev, {String? reason}) =>
    CommandAckResult('c-$status-$rev', status, rev, reasonCode: reason);

void main() {
  test('a stale rejection is retried once with the decision revision', () async {
    final sent = <int?>[];
    final out = await sendCasOnce(
      baseRevision: 4,
      send: (rev) async {
        sent.add(rev);
        return rev == 4
            ? ack('stale', 9, reason: 'proto.staleRevision')
            : ack('accepted', 9);
      },
    );
    expect(sent, [4, 9], reason: 'the retry uses the revision the hub decided at');
    expect(out.isAdmitted, isTrue);
  });

  test('an accepted first attempt is not retried', () async {
    final sent = <int?>[];
    final out = await sendCasOnce(
      baseRevision: 4,
      send: (rev) async {
        sent.add(rev);
        return ack('accepted', 4);
      },
    );
    expect(sent, [4]);
    expect(out.isAdmitted, isTrue);
  });

  test('a second stale is surfaced rather than looped', () async {
    final sent = <int?>[];
    final out = await sendCasOnce(
      baseRevision: 4,
      send: (rev) async {
        sent.add(rev);
        return ack('stale', (rev ?? 0) + 1, reason: 'proto.staleRevision');
      },
    );
    expect(sent, [4, 5], reason: 'exactly one retry');
    expect(out.needsRefresh, isTrue);
  });

  test('a command sent with no base revision is not retried', () async {
    final sent = <int?>[];
    final out = await sendCasOnce(
      baseRevision: null,
      send: (rev) async {
        sent.add(rev);
        return ack('accepted', 3);
      },
    );
    expect(sent, [null]);
    expect(out.isAdmitted, isTrue);
  });

  test('a stale with no fresher revision is not retried', () async {
    final sent = <int?>[];
    final out = await sendCasOnce(
      baseRevision: 4,
      send: (rev) async {
        sent.add(rev);
        return ack('stale', 4, reason: 'proto.staleRevision');
      },
    );
    expect(sent, [4]);
    expect(out.needsRefresh, isTrue);
  });
}
