import 'package:flutter_test/flutter_test.dart';
import 'package:reev_state/reev_state.dart' show WorkspaceKey;
import 'package:reev_app/shell/saved_workflows_hub.dart';

void main() {
  test('lists both archives through host/workflow/saved', () async {
    final calls = <String>[];
    final repo = SavedWorkflowsHubRepository((method, args) async {
      calls.add(method);
      // The channel takes an argument array: one options object as params[0].
      expect(args, hasLength(1));
      expect((args.single as Map)['cwd'], '/w');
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

  test('the files the hub could not read come back from the same reply', () async {
    var reads = 0;
    final repo = SavedWorkflowsHubRepository((method, args) async {
      reads++;
      return {
        'workflows': [
          {'name': 'ok', 'scope': 'project', 'path': '/w/.zcode/workflows/ok.dwf.ts'},
        ],
        'invalid': [
          {'path': '/w/.zcode/workflows/broken.dwf.ts', 'reason': 'unterminated: never closed'},
        ],
      };
    });

    final rows = await repo.list(const WorkspaceKey('/w'), '');
    // One read, both halves: dropping `invalid` would be a partial view of a reply we already hold.
    expect(reads, 1);
    expect(rows.length, 2);
    expect(rows.last['invalid'], isTrue);
    expect(rows.last['path'], '/w/.zcode/workflows/broken.dwf.ts');
    expect(rows.last['reason'], 'unterminated: never closed');
    // Distinct id from the saved file it is not.
    expect(rows.map((r) => r['id']).toSet().length, 2);
  });

  test('no transport is an error, not an empty archive', () async {
    final repo = SavedWorkflowsHubRepository(null);
    // `savedWorkflowsProvider` renders what this returns: `[]` would say "no saved workflows"
    // to a user whose transport is simply not up yet.
    expect(() => repo.list(const WorkspaceKey('/w'), ''), throwsA(isA<StateError>()));
  });

  test('start sends the workspace and returns the host run id and message', () async {
    final sent = <Map<String, dynamic>>[];
    final launch = await startSavedWorkflow((method, args) async {
      expect(method, 'host/workflow/start');
      expect(args, hasLength(1));
      sent.add(args.single as Map<String, dynamic>);
      return {'runId': 'run_1', 'message': 'Started'};
    }, cwd: '/w', name: 'nightly', scope: 'project', args: {'depth': 3});
    expect(launch.runId, 'run_1');
    expect(launch.message, 'Started');
    expect(sent.single, {'cwd': '/w', 'name': 'nightly', 'scope': 'project', 'args': {'depth': 3}});
  });

  test('start without a run id is an error, not a silent success', () async {
    expect(
      () => startSavedWorkflow((m, a) async => {'message': 'nope'}, cwd: '/w', name: 'x'),
      throwsA(isA<StateError>()),
    );
  });
}
