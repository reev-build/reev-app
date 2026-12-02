import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/busy_aggregator.dart';

void main() {
  test('idle when nothing runs and nothing is pending', () {
    expect(
        anyBusy(summaries: [
          {'sessionId': 'a', 'status': 'idle'}
        ], snapshots: [
          {'control': {'phase': 'idle'}, 'pendingInteractions': []}
        ]),
        isFalse);
    expect(anyBusy(summaries: const [], snapshots: const []), isFalse);
  });
  test('running summary, running phase, or pending interaction is busy', () {
    expect(
        anyBusy(summaries: [
          {'status': 'running'}
        ], snapshots: const []),
        isTrue);
    expect(snapshotBusy({'control': {'phase': 'running'}}), isTrue);
    expect(
        snapshotBusy({
          'pendingInteractions': [
            {'interactionId': 'i'}
          ]
        }),
        isTrue);
    expect(snapshotBusy({'control': 'x'}), isFalse);
  });
}
