import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_app/shell/subagents_hub.dart';
import 'package:reev_design/reev_design.dart';
import 'support/strict_host.dart';

void main() {
  test('stop, handoff and policy edits hit the hub and refresh', () async {
    final calls = <String, List<Map<String, dynamic>>>{};
    var pol = <String, dynamic>{'thresholdPct': 40, 'action': 'compact', 'maxDepth': 3};
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      (calls[m] ??= []).add(p);
      if (m == 'host/subagent-runs/list') return {'runs': []};
      if (m == 'host/subagent-runs/policyGet') {
        // The service answers with an envelope (subagent_runs.rs:25 reads
        // ["policy"]). Returning the bare map here is what let the hub read
        // nulls off the top level and pass.
        return {'policy': pol};
      }
      if (m == 'host/subagent-runs/policySet') pol = {...p};
      return null;
    }

    final c = ProviderContainer(
        overrides: [...strictHostOverrides(rpc)]);
    addTearDown(c.dispose);
    c.read(subagentRunsProvider);
    await Future<void>.delayed(Duration.zero);
    final n = c.read(subagentRunsProvider.notifier);
    await n.stop('r1');
    await n.stopChild('child-9');
    await n.handoff('r2');
    for (var i = 0; i < 5; i++) {
      await Future<void>.delayed(Duration.zero); // let refreshes settle
    }
    await n.setPolicy(const ReevSubagentPolicy(
        thresholdPct: 70, action: ReevContextAction.handoff, maxDepth: 5));
    // The stop handler reads `runId` and rejects a missing key (rpc.rs:1367);
    // the old payload was keyed `id`, so the stop never reached the store.
    expect(calls['host/subagent-runs/stop'], [
      {'runId': 'r1'}
    ]);
    // The directory's stop is the child-keyed one (rpc.rs:286).
    expect(calls['subagent/cancel'], [
      {'childSessionId': 'child-9'}
    ]);
    // Same handler family as stop: the service reads `runId` (rpc.rs:1494),
    // so this assertion used to pin the broken payload - the suite was green
    // while the handoff found no run.
    expect(calls['host/subagent-runs/handoff'], [
      {'runId': 'r2'}
    ]);
    expect(calls['host/subagent-runs/policySet'], [
      {'thresholdPct': 70, 'action': 'handoff', 'maxDepth': 5}
    ]);
    final s = c.read(subagentRunsProvider);
    expect(s.policy.action, ReevContextAction.handoff);
    expect(s.policy.thresholdPct, 70);
    // The assertions above read the optimistic set. Reopening the editor reads
    // policyGet, so read it back through the wire too - that is where the
    // envelope bug lived.
    await n.refresh();
    final back = c.read(subagentRunsProvider).policy;
    expect(back.thresholdPct, 70);
    expect(back.action, ReevContextAction.handoff);
    expect(back.maxDepth, 5);
    await Future<void>.delayed(Duration.zero);
    expect(calls['host/subagent-runs/list']!.length, greaterThanOrEqualTo(3));
  });
}
