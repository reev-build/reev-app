import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/screens/state_session_controller.dart';
import 'package:reev_app/shell/workflow_permission_header.dart';
import 'package:reev_session_pane/reev_session_pane.dart' as pane;

Map<String, dynamic> _ask({String tool = 'CreateWorkflow', Object? detail}) => {
      'interactionId': 'p1',
      'kind': 'permission',
      'createdAt': 1,
      'payload': {
        'kind': 'permission',
        'toolName': tool,
        'reason': 'Run workflow: build',
        'detail': detail ?? {'script': 'x', 'max_concurrency': 2},
        'options': [
          {'optionId': 'a1', 'label': 'Allow once', 'kind': 'allowOnce'},
          {'optionId': 'a2', 'label': 'Always', 'kind': 'allowAlways'},
          {'optionId': 'd', 'label': 'Deny', 'kind': 'deny'},
        ],
      },
    };

StateSessionController _c({
  List<Object?>? plain,
  List<Object?>? withContent,
  bool wired = true,
}) =>
    StateSessionController(
      sessionId: 's',
      loadOlderFn: () async {},
      stopFn: () async {},
      resolveFn: (i, o, t) async => plain?.addAll([o, t]),
      resolveContentFn: wired
          ? (i, o, t, content) async => withContent?.addAll([o, content])
          : null,
    );

void main() {
  test('workflow tool names match with case, separators and prefixes ignored', () {
    for (final n in ['CreateWorkflow', 'amend_workflow', 'mcp__zcode__FillWorkflowHole', 'save-workflow']) {
      expect(isWorkflowPermissionToolName(n), isTrue, reason: n);
    }
    for (final n in ['Bash', 'Workflow', null, '']) {
      expect(isWorkflowPermissionToolName(n), isFalse, reason: '$n');
    }
  });

  test('header only for a workflow tool with a Map detail and wired content path', () {
    expect(_c().permissionPrompt([_ask()])!.header, isA<WorkflowPermissionHeader>());
    expect(_c().permissionPrompt([_ask(tool: 'Bash')])!.header, isNull);
    expect(_c().permissionPrompt([_ask(detail: 'text only')])!.header, isNull);
    expect(_c(wired: false).permissionPrompt([_ask()])!.header, isNull);
    final h = _c().permissionPrompt([_ask()])!.header as WorkflowPermissionHeader;
    expect(h.request.requestId, 'p1');
    expect(h.request.kind, 'CreateWorkflow');
    expect(h.request.title, 'Run workflow');
    expect((h.request.input as Map)['max_concurrency'], 2);
  });

  test('blocked gates allowOnce and allowAlways only; deny stays enabled', () {
    final c = _c();
    final h = c.permissionPrompt([_ask()])!.header as WorkflowPermissionHeader;
    h.onSettingsBlockedChange(true);
    final p = c.permissionPrompt([_ask()])!;
    expect({for (final o in p.options) o.id: o.enabled}, {'a1': false, 'a2': false, 'd': true});
    (p.header as WorkflowPermissionHeader).onSettingsBlockedChange(false);
    expect(c.permissionPrompt([_ask()])!.options.every((o) => o.enabled), isTrue);
  });

  test('changed settings ride only on an allow answer; bare otherwise', () async {
    final plain = <Object?>[];
    final withContent = <Object?>[];
    final c = _c(plain: plain, withContent: withContent);
    var h = c.permissionPrompt([_ask()])!.header as WorkflowPermissionHeader;
    h.onSettingsChange(const pane.WorkflowAskSettingsContent(
        hasSubagentModel: true, subagentModel: 'p/m', hasMaxConcurrency: true, maxConcurrency: 4));
    await c.answerPermission('p1', 'a1');
    expect(plain, isEmpty);
    expect(withContent, ['a1', {'subagent_model': 'p/m', 'max_concurrency': 4}]);

    // null content (reset) sends the bare answer with no content key.
    h = c.permissionPrompt([_ask()])!.header as WorkflowPermissionHeader;
    h.onSettingsChange(const pane.WorkflowAskSettingsContent(hasMaxConcurrency: true, maxConcurrency: 3));
    h.onSettingsChange(null);
    await c.answerPermission('p1', 'a1');
    expect(plain, ['a1', null]);

    // deny never carries content, even with a changed draft.
    plain.clear();
    withContent.clear();
    h = c.permissionPrompt([_ask()])!.header as WorkflowPermissionHeader;
    h.onSettingsChange(const pane.WorkflowAskSettingsContent(hasMaxConcurrency: true, maxConcurrency: 3));
    await c.answerPermission('p1', 'd', text: 'no thanks');
    expect(withContent, isEmpty);
    expect(plain, ['d', 'no thanks']);
  });

  test('null subagent_model (back to session model) is kept as an explicit null', () async {
    final withContent = <Object?>[];
    final c = _c(withContent: withContent);
    final h = c.permissionPrompt([_ask()])!.header as WorkflowPermissionHeader;
    h.onSettingsChange(const pane.WorkflowAskSettingsContent(hasSubagentModel: true));
    await c.answerPermission('p1', 'a1');
    expect(withContent, ['a1', {'subagent_model': null}]);
  });
}
