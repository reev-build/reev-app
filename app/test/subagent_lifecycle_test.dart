import 'package:flutter_test/flutter_test.dart';
import 'package:reev_state/reev_state.dart';

import 'package:reev_app/shell/subagents_hub.dart';

/// d210: the sidebar refreshes on the engine's subagent lifecycle push, so a
/// run that starts (or ends) shows up without waiting for another trigger.
void main() {
  test('the engine slash name matches', () {
    expect(
      isSubagentLifecycleEvent(const ReevEvent('subagent/lifecycle', {
        'parentSessionId': 'p1',
        'childSessionId': 'c1',
        'status': 'running',
      })),
      isTrue,
    );
  });

  test('the channel/event broadcast form matches', () {
    expect(
      isSubagentLifecycleEvent(const ReevEvent('broadcast/onMessage', {
        'channel': 'subagent',
        'event': 'lifecycle',
        'childSessionId': 'c1',
      })),
      isTrue,
    );
  });

  test('other subagent traffic does not match', () {
    expect(
      isSubagentLifecycleEvent(const ReevEvent('subagent/progress', {'runId': 'r1'})),
      isFalse,
    );
    expect(
      isSubagentLifecycleEvent(const ReevEvent('v4/conversation/frame', {})),
      isFalse,
    );
  });
}
