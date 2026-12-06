import 'package:flutter_test/flutter_test.dart';
import 'package:reev_state/reev_state.dart' show WorkspaceKey;
import 'package:reev_app/shell/saved_workflows_hub.dart';

void main() {
  test('lists both archives through host/workflow/saved', () async {
    final calls = <String>[];
    final repo = SavedWorkflowsHubRepository((method, params) async {
      calls.add(method);
      expect(params['cwd'], '/w');
      return {
        'workflows': [
          {
            'name': 'nightly',
            'description': 'Audit the repo',
            'whenToUse': 'When asked for an audit',
            'args': {
              'depth': {'type': 'number', 'default': 2}
            },
            'scope': 'project',
            'path': '/w/.zcode/workflows/nightly.dwf.ts',
          },
          {
            'name': 'shared',
            'description': 'Global sweep',
            'scope': 'global',
            'path': '/home/.zcode/workflows/shared.dwf.ts',
          },
        ],
        'invalid': <Object>[],
      };
    });

    final rows = await repo.list(const WorkspaceKey('/w'), '');
    expect(calls, ['host/workflow/saved']);
    expect(rows.map((r) => r['id']), ['project:nightly', 'global:shared']);
    expect(rows.first['whenToUse'], 'When asked for an audit');
    expect(rows.first['args'], {
      'depth': {'type': 'number', 'default': 2}
    });
    // A row the hub did not describe keeps an empty description rather than a null.
    expect(rows[1]['description'], 'Global sweep');
  });

  test('no transport reads as an empty archive, not a throw', () async {
    final repo = SavedWorkflowsHubRepository(null);
    expect(await repo.list(const WorkspaceKey('/w'), ''), isEmpty);
  });

  test('start sends the workspace and returns the run id', () async {
    final sent = <Map<String, dynamic>>[];
    final runId = await startSavedWorkflow((method, params) async {
      expect(method, 'host/workflow/start');
      sent.add(params);
      return {'runId': 'run_1', 'message': 'Started'};
    }, cwd: '/w', name: 'nightly', scope: 'project', args: {'depth': 3});
    expect(runId, 'run_1');
    expect(sent.single, {'cwd': '/w', 'name': 'nightly', 'scope': 'project', 'args': {'depth': 3}});
  });

  test('start without a run id is an error, not a silent success', () async {
    expect(
      () => startSavedWorkflow((m, p) async => {'message': 'nope'}, cwd: '/w', name: 'x'),
      throwsA(isA<StateError>()),
    );
  });
}
