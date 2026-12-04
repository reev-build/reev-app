import 'package:flutter_test/flutter_test.dart';
import 'package:reev_state/reev_state.dart';

import 'package:reev_app/shell/subagents_hub.dart';

/// d211: the lifecycle push is the source for a run's childSessionId and its
/// title, and the payload may arrive wrapped.
void main() {
  test('the payload is read from the event or its notification wrapper', () {
    final bare = subagentLifecyclePayload(const ReevEvent('subagent/lifecycle', {
      'runId': 'r1',
      'childSessionId': 'c1',
      'title': 'Explore the auth flow',
      'status': 'running',
    }));
    expect(bare['childSessionId'], 'c1');
    expect(bare['title'], 'Explore the auth flow');

    final wrapped = subagentLifecyclePayload(const ReevEvent('subagent/lifecycle', {
      'notification': {
        'runId': 'r1',
        'childSessionId': 'c1',
        'title': '',
        'status': 'done',
      },
    }));
    expect(wrapped['childSessionId'], 'c1');
    expect(wrapped['status'], 'done');
  });

  test('a finish event carries no title, a start event does', () {
    final start = subagentLifecyclePayload(const ReevEvent('subagent.started', {
      'runId': 'r1',
      'childSessionId': 'c1',
      'agentType': 'explore',
      'description': 'Explore the auth flow',
    }));
    expect(start['description'], 'Explore the auth flow');
    final finish = subagentLifecyclePayload(const ReevEvent('subagent/lifecycle', {
      'runId': 'r1',
      'status': 'done',
      'title': '',
    }));
    expect(finish['title'], '');
  });
}
