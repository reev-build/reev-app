import 'package:flutter_test/flutter_test.dart';
import 'package:reev_session_pane/src/logic/remote_connection_error.dart';
import 'package:reev_session_pane/src/logic/workflow_input.dart';

void main() {
  group('workflow_input readers', () {
    test('name/script trim rules', () {
      expect(readWorkflowName({'name': '  ship it '}), 'ship it');
      expect(readWorkflowName({'name': '   '}), isNull);
      expect(readWorkflowName({'name': 3}), isNull);
      expect(readWorkflowScript({'script': 'a'}), 'a');
      expect(readWorkflowScript({'script': ''}), isNull);
    });
    test('max concurrency positive ints only', () {
      expect(readWorkflowMaxConcurrency({'max_concurrency': 4}), 4);
      expect(readWorkflowMaxConcurrency({'max_concurrency': 0}), isNull);
      expect(readWorkflowMaxConcurrency({'max_concurrency': null}), isNull);
    });
    test('retune: only run_id + max_concurrency', () {
      final r = readWorkflowRetuneCall(
          {'run_id': 'r1', 'max_concurrency': 3});
      expect(r?.runId, 'r1');
      expect(r?.requested, 3);
      final lift = readWorkflowRetuneCall(
          {'run_id': 'r1', 'max_concurrency': null});
      expect(lift?.requested, isNull);
      expect(readWorkflowRetuneCall({'run_id': 'r1'}), isNull);
      expect(
          readWorkflowRetuneCall(
              {'run_id': 'r1', 'max_concurrency': 3, 'name': 'x'}),
          isNull);
    });
    test('adjustable settings + script names models', () {
      final a = readWorkflowAdjustableSettings({
        'adjustable_settings': {'subagent_model': true, 'concurrency_ceiling': 8}
      });
      expect(a?.subagentModel, isTrue);
      expect(a?.defaultConcurrency, 8);
      expect(readWorkflowAdjustableSettings({}), isNull);
      expect(workflowScriptNamesModels({'model_bindings': {'a': 1}}), isTrue);
      expect(workflowScriptNamesModels({'model_bindings': {}}), isFalse);
    });
    test('amend script inherited: backfilled flag or both sources absent', () {
      expect(
          readWorkflowAmendScriptInherited({
            'predecessor': {'script_inherited': true},
            'script': 'x',
          }),
          isTrue);
      expect(readWorkflowAmendScriptInherited({'run_id': 'r'}), isTrue);
      expect(readWorkflowAmendScriptInherited({'path': '/w'}), isFalse);
      expect(isWorkflowAmendPredecessorLive(
              const WorkflowAmendPredecessor(status: 'running')),
          isTrue);
      expect(isWorkflowAmendPredecessorLive(
              const WorkflowAmendPredecessor(status: 'completed')),
          isFalse);
    });
    test('saved source: name is identity, args never null', () {
      final s = readWorkflowSaved({
        'saved': {'name': 'deploy', 'scope': 'project'}
      });
      expect(s?.name, 'deploy');
      expect(s?.args, isEmpty);
      expect(readWorkflowSaved({'saved': {'name': ' '}}), isNull);
    });
    test('save workflow input + arg declarations', () {
      final i = readSaveWorkflowInput({
        'name': 'deploy',
        'overwrite': true,
        'shadowing': 'hides_global',
        'args': {
          'env': {'type': 'string', 'required': true, 'default': 'prod'},
          'skip': {'type': 'boolean', 'default': false},
        },
      });
      expect(i.overwrite, isTrue);
      expect(i.shadowing, 'hides_global');
      expect(i.args.length, 2);
      expect(i.args[0].required, isTrue);
      expect(i.args[1].hasDefault, isTrue);
      expect(i.args[1].defaultValue, isFalse);
      expect(readSaveWorkflowInput({'shadowing': 'nope'}).shadowing, isNull);
      expect(formatWorkflowArgValue('raw'), 'raw');
      expect(formatWorkflowArgValue(3), '3');
    });
    test('hole target: display fill wins over backfilled input hole', () {
      final t = readWorkflowHoleTarget(
        {
          'run_id': 'r1',
          'hole_id': 'h1',
          'hole': {'name': 'input-name', 'line': 9},
        },
        const WorkflowDisplayFill(siteId: 'h1', name: 'fill-name', line: 4),
      );
      expect(t?.name, 'fill-name');
      expect(t?.line, 4);
      expect(t?.runId, 'r1');
    });
    test('tool name matching normalizes separators and case', () {
      expect(isAmendWorkflowToolCall(toolName: 'AmendWorkflow'), isTrue);
      expect(isFillWorkflowHoleToolCall(kind: 'fill_workflow_hole'), isTrue);
      expect(isSaveWorkflowToolCall(raw: {'tool_name': 'save-workflow'}),
          isTrue);
      expect(isSaveWorkflowToolCall(toolName: 'CreateWorkflow'), isFalse);
    });
    test('permission option display kind', () {
      expect(getPermissionOptionDisplayKind('allow_always'),
          PermissionOptionDisplayKind.allowAlways);
      expect(getPermissionOptionDisplayKind('Approve'),
          PermissionOptionDisplayKind.allowOnce);
      expect(getPermissionOptionDisplayKind('deny always'),
          PermissionOptionDisplayKind.rejectAlways);
      expect(getPermissionOptionDisplayKind('other'),
          PermissionOptionDisplayKind.custom);
    });
  });

  group('remote_connection_error', () {
    test('failure code: structured codes only', () {
      expect(
          getRemoteConnectionFailureCode(
              code: 'remote-host-unreachable', message: 'x'),
          'remote-host-unreachable');
      expect(
          getRemoteConnectionFailureCode(
              message: 'ZCODE_REMOTE_WORKSPACE_DISCONNECTED'),
          'ZCODE_REMOTE_WORKSPACE_DISCONNECTED');
      expect(getRemoteConnectionFailureCode(code: 'ENOENT', message: 'x'),
          isNull);
    });
    test('classifier: disconnected + auth fallback + variants', () {
      final d = classifyRemoteConnectionError(
          errorCode: 'ZCODE_REMOTE_WORKSPACE_DISCONNECTED');
      expect(d.category, 'disconnected');
      expect(d.titleKey, 'remSendUnavailable');
      expect(d.primaryAction, RemoteConnectionAction.connect);

      final a = classifyRemoteConnectionError(
          errorCode: 'remote-preflight-failed',
          error: 'All configured authentication methods failed');
      expect(a.titleKey, 'remErrAuthentication');
      expect(a.primaryAction, RemoteConnectionAction.editAuth);

      final w = classifyRemoteConnectionError(
          errorCode: 'remote-host-unreachable', targetKind: 'wsl');
      expect(w.titleKey, 'remErrHostUnreachableWsl');

      final r = classifyRemoteConnectionError(
          errorCode: 'remote-recovery-budget-exhausted',
          recoveryAttempt: 3,
          recoveryLimit: 5);
      expect(r.values, {'attempt': '3', 'limit': '5'});

      final dl = classifyRemoteConnectionError(
          errorCode: 'remote-install-failed', targetKind: 'ssh');
      expect(dl.allowRemoteDownload, isTrue);
    });
    test('standalone toast suppression', () {
      expect(shouldShowStandaloneRemoteErrorToast(
          'source-server-upgrade-required'), isFalse);
      expect(shouldShowStandaloneRemoteErrorToast('remote-host-unreachable'),
          isTrue);
    });
  });
}
