import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';
import 'test_fonts.dart';
import 'support/strings.dart';

ToolCallRow r(String id, String tool, String status, Map<String, Object?> input,
        {Map<String, Object?>? extra}) =>
    ToolCallRow.fromJson({
      'toolCallId': id,
      'toolName': tool,
      'status': status,
      'input': input,
      ...?extra,
    });

Widget host(Widget child) => MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ReevTheme.zaiDark(),
      home: Scaffold(
        body: Padding(padding: const EdgeInsets.all(16), child: child),
      ),
    );

void main() {
  setUpAll(loadTestFonts);
  final reg = ToolRendererRegistry();
  const ctx = ToolContext(workspacePath: '/ws');
  final en = ToolStrings('en');

  // Reference ToolLayout.tsx:118 @82a618d4 - the status word is drawn when the renderer
  // asks for it or the row failed, and never twice: a live Bash card's kind
  // label already says "Running" (execute.tsx:351-360 @82a618d4), so the word appeared
  // beside itself.
  testWidgets('a running Bash card says Running once, not twice', (t) async {
    await t.pumpWidget(host(ToolCard(l10n: stringsFor('en'), 
      id: 'run',
      spec: reg.build(
          r('run', 'Bash', 'running', {'command': 'flutter test'}), ctx),
    )));
    await t.pump(const Duration(milliseconds: 100));
    expect(find.text(en.t('running')), findsOneWidget);
  });

  testWidgets('a completed card carries no status word', (t) async {
    await t.pumpWidget(host(ToolCard(l10n: stringsFor('en'), 
      id: 'done',
      spec: reg.build(
          r('done', 'Bash', 'success', {
            'command': 'flutter test'
          }, extra: {
            'output': {'text': 'ok'}
          }),
          ctx),
    )));
    await t.pump(const Duration(milliseconds: 100));
    expect(find.text(en.t('done')), findsNothing);
    expect(find.text(en.t('terminal')), findsOneWidget);
  });

  // The ruling: on a terminal row the exit code is the whole statement. A
  // non-zero exit is a completed call that produced a failure, so the body
  // opens with "Exit code N" and the row paints no status word over it -
  // neither "done" (which would read as success) nor "failed" (which would be
  // true of the command and false of the call). Tool cards: exit code in the
  // body, no word in the header.
  testWidgets('a non-zero exit carries no status word and opens with the exit code',
      (t) async {
    final spec = reg.build(
        r('exit1', 'Bash', 'success', {'command': 'cargo test'}, extra: {
          'output': {
            'text': 'test result: FAILED. 3 passed; 1 failed',
            'display': {
              'kind': 'bash',
              'stdout': '',
              'stderr': '',
              'exitCode': 1
            }
          }
        }),
        ctx);
    // The fact is in the body, first line, ahead of any output.
    expect(spec.bodyText, startsWith('Exit code 1\n'));
    expect(spec.bodyText, contains('3 passed; 1 failed'));
    // And no word is drawn for it: the row is a completed call.
    expect(spec.showStatusLabel, isFalse);
    expect(spec.showFailureStatus, isFalse);

    await t.pumpWidget(host(ToolCard(l10n: stringsFor('en'), 
      id: 'exit1',
      spec: spec,
    )));
    await t.pump(const Duration(milliseconds: 100));
    expect(find.text(en.t('done')), findsNothing);
    expect(find.text(en.t('failed')), findsNothing);
    // The fact lives in the body, and the body is one tap away now.
    await t.tap(find.text(en.t('terminal')));
    await t.pumpAndSettle();
    expect(find.textContaining('Exit code 1'), findsOneWidget);
  });

  // Reference ToolLayout.tsx:241-290 @82a618d4 - the word is the status word; the error
  // lives in the tooltip behind it, not in the word.
  testWidgets('a failed card shows the status word, not the error', (t) async {
    await t.pumpWidget(host(ToolCard(l10n: stringsFor('en'), 
      id: 'fail',
      spec: reg.build(
          r('fail', 'Read', 'error', {
            'file_path': '/ws/lib/main.dart'
          }, extra: {
            'error': {'code': 'E', 'message': 'not found anywhere'}
          }),
          ctx),
    )));
    await t.pump(const Duration(milliseconds: 100));
    expect(find.text(en.t('failed')), findsOneWidget);
    expect(find.textContaining('not found anywhere'), findsNothing);
  });

  testWidgets('the failure word opens the error with a copy action', (t) async {
    final copied = <MethodCall>[];
    t.binding.defaultBinaryMessenger.setMockMethodCallHandler(
      SystemChannels.platform,
      (call) async {
        copied.add(call);
        return null;
      },
    );
    addTearDown(() => t.binding.defaultBinaryMessenger
        .setMockMethodCallHandler(SystemChannels.platform, null));

    await t.pumpWidget(host(ToolCard(l10n: stringsFor('en'), 
      id: 'fail',
      spec: reg.build(
          r('fail', 'Read', 'error', {
            'file_path': '/ws/lib/main.dart'
          }, extra: {
            'error': {'code': 'E', 'message': 'not found anywhere'}
          }),
          ctx),
    )));
    await t.pump(const Duration(milliseconds: 100));

    await t.tap(find.text(en.t('failed')));
    await t.pumpAndSettle();

    expect(find.textContaining('not found anywhere'), findsOneWidget);
    expect(find.byIcon(Icons.copy), findsOneWidget);
    expect(find.byIcon(Icons.check), findsNothing);

    await t.tap(find.byIcon(Icons.copy));
    await t.pump();

    final setData = copied
        .where((c) => c.method == 'Clipboard.setData')
        .map((c) => (c.arguments as Map)['text'])
        .toList();
    expect(setData, ['not found anywhere']);
    expect(find.byIcon(Icons.check), findsOneWidget);

    // The reference holds the check for 1500ms (ToolLayout.tsx:226-238 @82a618d4).
    await t.pump(const Duration(milliseconds: 1600));
    expect(find.byIcon(Icons.copy), findsOneWidget);
  });

  // The gate, not a blanket rule: five renderers pass showStatusLabel and keep
  // their word in every state (send-message, respond-to-coordinator, task-stop,
  // task-output, resume-workflow-run).
  testWidgets('a renderer that asks for a status word keeps it', (t) async {
    await t.pumpWidget(host(ToolCard(l10n: stringsFor('en'), 
      id: 'msg',
      spec: ToolCardSpec(
        kindLabel: 'Message',
        primaryText: 'Ahmed',
        status: CardStatus.running,
        statusLabel: en.t('running'),
        showStatusLabel: true,
      ),
    )));
    await t.pump(const Duration(milliseconds: 100));
    expect(find.text('Message'), findsOneWidget);
    expect(find.text(en.t('running')), findsOneWidget);
  });
  for (final locale in ['en', 'ar']) {
    final c = ToolContext(workspacePath: '/ws', l10n: ToolStrings(locale));
    final l = c.l10n.generated;
    for (final name in ['SendMessage', 'TaskStop']) {
      test('$name ordinary success has no explicit outcome ($locale)', () {
        expect(
            reg.build(r('x', name, 'success', {}), c).showStatusLabel, isFalse);
      });
      test('$name cancelled keeps stopped word ($locale)', () {
        final spec = reg.build(r('x', name, 'cancelled', {}), c);
        expect(spec.showStatusLabel, isTrue);
        expect(spec.statusLabel, l.chatToolCallStatusStopped);
      });
    }
    test('coordinator success display keeps queued word ($locale)', () {
      final spec = reg.build(
          r('x', 'RespondToCoordinator', 'success', {}, extra: {
            'display': {'kind': 'respond_to_coordinator', 'status': 'success'}
          }),
          c);
      expect(spec.showStatusLabel, isTrue);
      expect(spec.statusLabel, l.chatToolCallRespondToCoordinatorQueued);
    });
    test('resume display keeps its own background word ($locale)', () {
      // The resume card's label is the batch's own key (wfResumeInBackground),
      // not the reference's chatToolCall.workflow.resumeRun.inBackground: the
      // batch had already built this card. What the status-word patch adds is
      // the request to draw it at all.
      final spec = buildWorkflowResume(
          r('x', 'ResumeWorkflowRun', 'success', {}, extra: {
            'display': {'kind': 'resume_workflow_run', 'runId': 'run-1'}
          }),
          c);
      expect(spec.showStatusLabel, isTrue);
      expect(spec.statusLabel, c.l10n.t('wfResumeInBackground'));
    });
    for (final entry in <String, String>{
      'not_ready': l.chatToolCallTaskOutputRunning,
      'timeout': l.chatToolCallTaskOutputTimeout,
      'success': l.chatToolCallTaskOutputRetrieved,
    }.entries) {
      test('task output ${entry.key} keeps outcome ($locale)', () {
        final spec = reg.build(
            r('x', 'TaskOutput', 'success', {}, extra: {
              'display': {
                'kind': 'task_output',
                'retrievalStatus': entry.key,
                'taskStatus': 'completed',
                'output': ''
              }
            }),
            c);
        expect(spec.showStatusLabel, isTrue);
        expect(spec.statusLabel, entry.value);
      });
    }
    test('task output logical failure is not a successful retrieval ($locale)',
        () {
      final spec = reg.build(
          r('x', 'TaskOutput', 'success', {}, extra: {
            'display': {
              'kind': 'task_output',
              'retrievalStatus': 'success',
              'taskStatus': 'lost',
              'output': ''
            }
          }),
          c);
      expect(spec.showFailureStatus, isTrue);
      expect(spec.statusLabel, l.chatToolCallTaskOutputTaskFailed);
    });
  }
  testWidgets('completed explicit outcome is inline, with no repeated kind',
      (t) async {
    await t.pumpWidget(host(const ToolCard(l10n: const ToolStrings('en'), 
        id: 'x',
        spec: ToolCardSpec(
            kindLabel: 'Task output',
            status: CardStatus.done,
            statusLabel: 'Retrieved',
            showStatusLabel: true))));
    expect(find.text('Retrieved'), findsOneWidget);
    expect(find.text('Task output'), findsOneWidget);
  });
  testWidgets('empty explicit label creates no word', (t) async {
    await t.pumpWidget(host(const ToolCard(l10n: const ToolStrings('en'), 
        id: 'x',
        spec: ToolCardSpec(
            kindLabel: 'Task output',
            status: CardStatus.done,
            statusLabel: '',
            showStatusLabel: true))));
    expect(
        find.byWidgetPredicate(
            (w) => w.runtimeType.toString() == '_FailureStatusWord'),
        findsNothing);
  });
}
