// ChatErrorBanner logic + widget, BackgroundTaskElapsedLabel,
// MessageChangeSummaryPanel, WorkflowPermissionHoles.
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

Widget _app(Widget child, {bool rtl = false}) => MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ReevTheme.zaiLight(),
      locale: Locale(rtl ? 'ar' : 'en'),
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      home: Scaffold(body: SingleChildScrollView(child: child)),
    );

void main() {
  group('chat error logic', () {
    String t(String k, [Map<String, String>? v]) {
      var out = k;
      v?.forEach((key, value) => out = '$out{$key=$value}');
      return out;
    }

    test('model config missing localizes by target', () {
      const e = PaneUiError(code: 'MODEL_CONFIG_MISSING', message: 'x');
      expect(isModelConfigMissingError(e), isTrue);
      expect(resolveChatErrorDisplayMessage(e, t), 'errNoModel');
      expect(resolveChatErrorDisplayMessage(e, t, modelConfigTarget: 'remote'),
          'errRemoteNoModel');
    });

    test('remote seam wins over everything', () {
      const e = PaneUiError(code: 'MODEL_CONFIG_MISSING', message: 'x');
      expect(
          resolveChatErrorDisplayMessage(e, t,
              remoteFailureMessage: (_) => 'remote-msg'),
          'remote-msg');
    });

    test('claude unknown command parses verbatim zh format', () {
      const e = PaneUiError(
          code: 'CLAUDE_UNKNOWN_COMMAND',
          message: 'Claude Code 未知命令 /deploy（参数：--force）。');
      expect(resolveChatErrorDisplayMessage(e, t),
          'errClaudeUnknownCommandArgs{command=/deploy}{args=--force}');
    });

    test('provider business table maps codes', () {
      const e = PaneUiError(code: '1005', message: 'quota');
      expect(resolveChatErrorDisplayMessage(e, t), 'errBiz1005');
    });

    test('suspicious empty result', () {
      const e = PaneUiError(
          message:
              'Model returned no text, no tool calls, and no usage before completing the turn.');
      expect(resolveChatErrorDisplayMessage(e, t), 'errSuspiciousEmpty');
    });

    test('localized code set beats raw message', () {
      const e =
          PaneUiError(code: 'OWNER_COMMAND_FAILED', message: 'raw english');
      expect(resolveChatErrorDisplayMessage(e, t),
          'errCode_OWNER_COMMAND_FAILED');
    });

    test('unknown code falls back to the raw message', () {
      const e = PaneUiError(code: 'WHATEVER', message: 'plain message');
      expect(resolveChatErrorDisplayMessage(e, t), 'plain message');
    });

    test('suppression only for historical model-unavailable residue', () {
      expect(
          shouldSuppressChatErrorBanner(const PaneUiError(
              code: 'ZCODE_RUNTIME_MODEL_UNAVAILABLE',
              message:
                  'x The model used by this historical task is no longer available')),
          isTrue);
      expect(
          shouldSuppressChatErrorBanner(const PaneUiError(
              code: 'ZCODE_RUNTIME_MODEL_UNAVAILABLE', message: 'live')),
          isFalse);
    });

    test('copy text keeps heading, summary, trace id, detail order', () {
      final text = buildErrorCopyText(
          (k, [v]) => v == null ? k : '$k${v['traceId']}',
          message: 'm',
          detail: 'd',
          traceId: 'T');
      expect(
          text,
          'errCopyHeading\n\nerrCopySummary\nm\n\nerrCopyTraceIdT\n'
          '\nerrCopyDetail\nd');
    });
  });

  testWidgets('banner: message, details sheet, copy, dismiss', (t) async {
    var dismissed = false;
    TestWidgetsFlutterBinding.ensureInitialized();
    final clipboard = <String>[];
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(SystemChannels.platform, (call) async {
      if (call.method == 'Clipboard.setData') {
        clipboard.add((call.arguments as Map)['text'] as String);
      }
      return null;
    });
    await t.pumpWidget(_app(ChatErrorBanner(
      error: const PaneUiError(
          code: 'WHATEVER', message: 'plain message', detail: 'stack', traceId: 'T1'),
      onDismiss: () => dismissed = true,
      onRetry: () {},
    )));
    await t.pumpAndSettle();
    expect(find.text('plain message'), findsOneWidget);
    expect(find.byKey(const Key('chat-error-details')), findsOneWidget);
    await t.tap(find.byKey(const Key('chat-error-details')));
    await t.pumpAndSettle();
    expect(find.text('stack'), findsOneWidget);
    await t.tap(find.text('Hide details'));
    await t.pumpAndSettle();
    await t.tap(find.byKey(const Key('chat-error-copy')));
    await t.pumpAndSettle();
    expect(clipboard.single, contains('plain message'));
    expect(clipboard.single, contains('TraceID: T1'));
    expect(clipboard.single, contains('stack'));
    await t.tap(find.byKey(const Key('chat-error-dismiss')));
    expect(dismissed, isTrue);
    // Let the toast timer drain.
    await t.pump(const Duration(seconds: 5));
  });

  testWidgets('banner: model-config-missing shows only Set models', (t) async {
    await t.pumpWidget(_app(ChatErrorBanner(
      error: const PaneUiError(code: 'model_config_missing', message: 'x'),
      onOpenModelSettings: () {},
      onRetry: () {},
    )));
    await t.pumpAndSettle();
    expect(find.byKey(const Key('chat-error-set-models')), findsOneWidget);
    expect(find.byKey(const Key('chat-error-retry')), findsNothing);
    expect(find.byKey(const Key('chat-error-copy')), findsNothing);
  });

  testWidgets('banner: reconnect replaces retry on remote failures', (t) async {
    await t.pumpWidget(_app(ChatErrorBanner(
      error: const PaneUiError(
          code: 'ZCODE_REMOTE_WORKSPACE_DISCONNECTED', message: 'x'),
      isRemoteConnectionFailure: true,
      onReconnect: () {},
      onRetry: () {},
    )));
    await t.pumpAndSettle();
    expect(find.byKey(const Key('chat-error-reconnect')), findsOneWidget);
    expect(find.byKey(const Key('chat-error-retry')), findsNothing);
  });

  test('elapsed label formatting', () {
    final s = PaneStrings.forLocale(const Locale('en'));
    expect(formatBackgroundTaskElapsedLabel(500, s), 'Running for 1s');
    expect(formatBackgroundTaskElapsedLabel(59000, s), 'Running for 59s');
    expect(formatBackgroundTaskElapsedLabel(61000, s), 'Running for 1m 1s');
    expect(formatBackgroundTaskElapsedLabel(600000, s), 'Running for 10m 0s');
  });

  test('elapsed clock never moves backwards vs baseline', () {
    const job = BackgroundTaskJob(jobId: 'j', elapsedMs: 5000);
    expect(job.elapsedAt(100000), 5000);
    const job2 = BackgroundTaskJob(jobId: 'j', startedAt: 90000);
    expect(job2.elapsedAt(100000), 10000);
  });

  testWidgets('change summary panel: counts, expand, rewind', (t) async {
    var rewound = false;
    String? opened;
    const summary = PaneChangeSummary(files: [
      ChangeSummaryFile(path: 'lib/a.dart', added: 3, removed: 1, hasDiff: true),
      ChangeSummaryFile(path: 'lib/b.dart', added: 2),
    ]);
    await t.pumpWidget(_app(MessageChangeSummaryPanel(
      summary: summary,
      onToggleFiles: () => rewound = true,
      onOpenDiff: (p) => opened = p,
    )));
    await t.pumpAndSettle();
    expect(find.text('2 files changed'), findsOneWidget);
    expect(find.text('+5'), findsNothing); // header is a single rich text
    expect(find.text('Undo'), findsOneWidget);
    // Collapsed by default.
    expect(find.text('Review'), findsNothing);
    await t.tap(find.byKey(const Key('cs-toggle')));
    await t.pumpAndSettle();
    expect(find.text('Review'), findsNWidgets(2));
    await t.tap(find.byKey(const Key('cs-file-lib/a.dart')));
    await t.pumpAndSettle();
    expect(opened, 'lib/a.dart');
    await t.tap(find.byKey(const Key('cs-rewind')));
    expect(rewound, isTrue);
  });

  testWidgets('change summary panel: reverted disables rewind', (t) async {
    const summary = PaneChangeSummary(
        files: [ChangeSummaryFile(path: 'a', added: 1)],
        fileState: 'reverted');
    await t.pumpWidget(_app(MessageChangeSummaryPanel(
        summary: summary, onToggleFiles: () {})));
    await t.pumpAndSettle();
    final button = t.widget<TextButton>(
        find.ancestor(of: find.text('Undone'), matching: find.byType(TextButton)));
    expect(button.onPressed, isNull);
  });

  testWidgets('workflow holes: empty hides, chips + note otherwise', (t) async {
    await t.pumpWidget(_app(const WorkflowPermissionHoles(holes: [])));
    expect(find.byKey(const Key('workflow-permission-holes')), findsNothing);
    await t.pumpWidget(_app(const WorkflowPermissionHoles(holes: [
      WorkflowPermissionHole(siteId: 'h1', name: 'Pick vendor'),
      WorkflowPermissionHole(siteId: 'h2', name: 'Budget'),
    ])));
    await t.pumpAndSettle();
    expect(find.text('Holes'), findsOneWidget);
    expect(find.text('Pick vendor'), findsOneWidget);
    expect(find.text('The run pauses at a hole until the agent fills it.'),
        findsOneWidget);
  });
  saveWorkflowBlockTests();
}

// --- SaveWorkflowPermissionBlock -------------------------------------------

void saveWorkflowBlockTests() {
  group('save workflow permission block', () {
    Map<String, Object?> baseInput() => {
          'name': 'deploy-app',
          'description': 'Deploys the app to production.',
          'whenToUse': 'When the user asks to deploy.',
          'path': '/w/.reev/workflows/deploy-app.md',
          'scope': 'project',
          'overwrite': false,
          'script': 'workflow deploy() { run tests; }',
          'args': {
            'env': {
              'type': 'string',
              'required': true,
              'default': 'prod',
              'description': 'Target environment.',
            },
          },
        };

    testWidgets('new-save title, metadata, args table, closed script',
        (tester) async {
      await tester.pumpWidget(_app(SaveWorkflowPermissionBlock(
          input: baseInput(), resetKey: 'r1')));
      await tester.pump();
      expect(find.byKey(const Key('save-workflow-permission-block')),
          findsOneWidget);
      expect(find.text('deploy-app'), findsOneWidget);
      expect(find.text('/w/.reev/workflows/deploy-app.md'), findsOneWidget);
      expect(find.text('env'), findsOneWidget);
      expect(find.text('prod'), findsOneWidget);
      expect(find.byKey(const Key('workflow-overwrite-hint')), findsNothing);
      // Script collapsed by default (original: useState(false)).
      expect(find.textContaining('workflow deploy'), findsNothing);
      await tester.tap(find.byKey(const Key('wf-save-script-toggle')));
      await tester.pump();
      expect(find.textContaining('workflow deploy'), findsOneWidget);
    });

    testWidgets('overwrite gets its own title, badge and hint', (tester) async {
      final input = baseInput()..['overwrite'] = true;
      await tester.pumpWidget(_app(
          SaveWorkflowPermissionBlock(input: input, resetKey: 'r2')));
      await tester.pump();
      expect(find.byKey(const Key('workflow-overwrite-hint')), findsOneWidget);
      expect(find.text('OVERWRITE'), findsOneWidget);
    });

    testWidgets('args preview caps at 8 rows with show-all toggle',
        (tester) async {
      final args = <String, Object?>{};
      for (var i = 0; i < 10; i++) {
        args['arg$i'] = {'type': 'string'};
      }
      final input = baseInput()..['args'] = args;
      await tester.pumpWidget(_app(
          SaveWorkflowPermissionBlock(input: input, resetKey: 'r3')));
      await tester.pump();
      expect(find.text('arg7'), findsOneWidget);
      expect(find.text('arg8'), findsNothing);
      await tester.tap(find.byKey(const Key('wf-save-args-toggle')));
      await tester.pump();
      expect(find.text('arg9'), findsOneWidget);
    });

    testWidgets('fold state resets when the request key changes',
        (tester) async {
      await tester.pumpWidget(_app(SaveWorkflowPermissionBlock(
          input: baseInput(), resetKey: 'r4')));
      await tester.pump();
      await tester.tap(find.byKey(const Key('wf-save-script-toggle')));
      await tester.pump();
      expect(find.textContaining('workflow deploy'), findsOneWidget);
      await tester.pumpWidget(_app(SaveWorkflowPermissionBlock(
          input: baseInput(), resetKey: 'r5')));
      await tester.pump();
      expect(find.textContaining('workflow deploy'), findsNothing);
    });
  });
}
