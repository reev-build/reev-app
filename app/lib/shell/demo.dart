import 'dart:async';

import 'package:reev_composer/reev_composer.dart';
import 'package:reev_state/reev_state.dart';

import '../bootstrap.dart';
import 'connection.dart';
import 'review_hub.dart';
import 'services.dart';

/// Debug-only demo mode (emulator a11y runs): build with
/// `--dart-define=REEV_DEMO=true` to skip the connect screen and load a local
/// scripted session with the real UI (chat, tool cards, work group, docks,
/// composer, sidebar, files/git/settings routes). Never set in production.
const kReevDemo = bool.fromEnvironment('REEV_DEMO');

final demoConnection = HubConnection(
  uri: Uri.parse('ws://demo.local'),
  token: 'demo',
  clientId: 'demo-client',
  origin: 'demo',
);

/// Debug-only demo route: `--dart-define=REEV_DEMO_ROUTE=session|files|git|diff|settings|sidebar|review`
/// picks the first screen so the emulator can drive each one directly.
/// Default 'session' opens the scripted conversation.
const kReevDemoRoute = String.fromEnvironment('REEV_DEMO_ROUTE', defaultValue: 'session');

/// Debug-only stress fixture: `--dart-define=REEV_DEMO_STRESS=N` repeats the
/// tool-call block N times and multiplies the demo session list by N, so the
/// heavy screens are measured with many rows on them instead of with the
/// ten-row a11y fixture. 0 or 1 (the default) leaves the fixture exactly as the
/// a11y run expects it, which is why the repetition lives here and not in the
/// real screens.
const kReevDemoStress = int.fromEnvironment('REEV_DEMO_STRESS', defaultValue: 0);

int get _demoReps => kReevDemoStress <= 1 ? 1 : kReevDemoStress;

const demoSessionId = 'demo-session';

/// Scripted turn id carried by the demo conversation rows; the demo review
/// fixture hangs off it.
const demoTurnId = 't1';

/// Demo review fixture: the /review command itself is hub-interpreted (real
/// hub only), but the review SCREEN is testable in demo via
/// REEV_DEMO_ROUTE=review against this fixed dataset.
class DemoReviewController extends ReviewController {
  @override
  ReviewState build((String?, String?) arg) => const ReviewState(
        loading: false,
        files: [
          ReviewFile(
            path: 'lib/parser.dart',
            contentHash: 'demo-hash-1',
            kind: 'text',
            binary: false,
            fromShellCommand: false,
            hasGitRepo: true,
            countsKnown: true,
            added: 42,
            removed: 7,
          ),
          ReviewFile(
            path: 'test/parser_test.dart',
            contentHash: 'demo-hash-2',
            kind: 'text',
            binary: false,
            fromShellCommand: true,
            hasGitRepo: true,
            countsKnown: true,
            added: 30,
            removed: 0,
          ),
        ],
        secrets: [],
        ci: ReviewCi(state: ReviewCiState.passing, checkName: 'tests'),
      );
}

class DemoSessionsIndex implements SessionsIndexTransport {
  @override
  Future<String> subscribe(String workspaceId,
      {required void Function(SessionsIndexFrame) onFrame}) async {
    scheduleMicrotask(() => onFrame(
        SessionsIndexFrame.snapshot({
          'workspaceId': workspaceId,
          'logEpoch': 'demo',
          'sessions': [
            for (var i = 0; i < _demoReps; i++)
              <String, Object?>{
                'sessionId': i == 0 ? demoSessionId : 'demo-session-$i',
                'title': i == 0 ? 'Drive the app' : 'Demo session $i',
                'status': i % 3 == 0 ? 'idle' : 'running',
                'lastActivityAt': DateTime.now().millisecondsSinceEpoch,
              },
          ],
        }, toSeq: 1)));
    return 'demo-sessions-sub';
  }

  @override
  Future<void> unsubscribe(String id) async {}
}

/// Scripted rows exercised by the emulator a11y run: user text, markdown with
/// LaTeX, reasoning, regular tool rows (folded into the single work group) and
/// an official computer-use sequence (folded into the nested CUA group).
///
/// With REEV_DEMO_STRESS set the tool block repeats, so a frame measurement has
/// a transcript with many tool rows to scroll instead of ten. Every repetition
/// gets its own rowId and toolCallId: a duplicated id is a different widget
/// tree, and the point is to measure the tree a real session produces.
List<Row> demoRows() {
  const head = <Row>[
    {'rowId': 1, 'kind': 'userInput', 'origin': 'realUser', 'text': 'Summarize the parser and check it in the app', 'turnId': 't1'},
    {'rowId': 2, 'kind': 'assistantText', 'text': 'I will read the parser, run the tests, then drive the UI.\n\n**Plan**\n\n1. Read `parser.dart`\n2. Search for token usage\n3. Run the test suite\n\nInline math: \$E = mc^2\$\n\n```dart\nfinal tokens = lex(source);\n```', 'turnId': 't1'},
    {'rowId': 3, 'kind': 'reasoning', 'text': 'Mapping the token flow before editing anything.', 'turnId': 't1'},
  ];
  const toolBlock = <Row>[
    {'kind': 'toolCall', 'toolCallId': 'tc1', 'toolName': 'Read', 'status': 'success', 'input': {'file_path': '/lib/parser.dart'}, 'turnId': 't1'},
    {'kind': 'toolCall', 'toolCallId': 'tc2', 'toolName': 'Grep', 'status': 'success', 'input': {'pattern': 'Token'}, 'turnId': 't1'},
    {'kind': 'toolCall', 'toolCallId': 'tc3', 'toolName': 'Bash', 'status': 'success', 'input': {'command': 'flutter test'}, 'turnId': 't1'},
    {'kind': 'toolCall', 'toolCallId': 'tc4', 'toolName': 'mcp__computer-use__list_apps', 'status': 'success', 'input': {}, 'turnId': 't1'},
    {'kind': 'toolCall', 'toolCallId': 'tc5', 'toolName': 'mcp__computer-use__screenshot', 'status': 'success', 'input': {}, 'turnId': 't1'},
    {'kind': 'toolCall', 'toolCallId': 'tc6', 'toolName': 'mcp__computer-use__click', 'status': 'success', 'input': {'x': 120, 'y': 480}, 'turnId': 't1'},
  ];
  const tail = <Row>[
    {'kind': 'assistantText', 'text': 'Done. The parser lexes 42 tokens and all 160 tests pass; the app flow works end to end.', 'turnId': 't1'},
  ];
  var id = 3;
  final rows = <Row>[...head];
  for (var r = 0; r < _demoReps; r++) {
    for (final t in toolBlock) {
      rows.add(<String, dynamic>{...t, 'rowId': ++id, 'toolCallId': '${t['toolCallId']}-$r'});
    }
  }
  for (final t in tail) {
    rows.add(<String, dynamic>{...t, 'rowId': ++id});
  }
  return rows;
}

class DemoTransport implements ConversationTransport {
  @override
  Future<SubscribeAck> subscribe(String sessionId,
      {int? sinceSeq,
      bool forceSnapshot = false,
      required void Function(String, ConversationFrame) onFrame}) async {
    final rows = demoRows();
    scheduleMicrotask(() => onFrame(
        'demo-sub',
        ConversationFrame.snapshot(
            ConversationSnapshot(
                seq: 1,
                rows: RowsWindow(
                    window: rows, totalCount: rows.length, firstRowId: 1)),
            toSeq: 1)));
    return const SubscribeAck('demo-sub');
  }

  @override
  Future<void> unsubscribe(String id) async {}
  @override
  Future<void> recover(String id, {required int fromSeq}) async {}
  @override
  Future<List<Row>> rowsRange(String sessionId,
          {required int beforeRowId, required int limit}) async =>
      [];
}

class DemoPort implements ComposerPort {
  @override
  String newCommandId() => 'demo-cmd';
  @override
  Future<SendResult> sendText(SendTextRequest r) async {
    // Delta-39 demo: UI-owned slash commands are intercepted hub-side in the
    // real app; here the demo port returns the same clientAction payloads so
    // the app-side handlers are exercisable in the demo environment.
    final t = r.text.trim();
    if (t.startsWith('/review')) {
      return const SendResult(SendOutcome.accepted,
          clientAction: {'type': 'openReview', 'sessionId': demoSessionId});
    }
    if (t.startsWith('/model')) {
      return const SendResult(SendOutcome.accepted,
          clientAction: {'type': 'openModelPicker', 'sessionId': demoSessionId});
    }
    return const SendResult(SendOutcome.accepted);
  }
  @override
  Future<void> stop(String s) async {}
  @override
  Future<List<FileHit>> searchFiles(String w, String q) async => [];
  @override
  Future<String> uploadAttachment(String id, String n, void Function(double) p) async => 'demo';
}

/// ConnectedEnv without a server: scripted transport + demo composer port +
/// one demo workspace/project so the sidebar and all routes render.
ConnectedEnv demoEnv() {
  final registry = AttachmentRegistry();
  return ConnectedEnv(
    overrides: [
      conversationTransportProvider.overrideWithValue(DemoTransport()),
      composerPortProvider.overrideWithValue(DemoPort()),
      attachmentRegistryProvider.overrideWithValue(registry),
      sessionsIndexTransportProvider.overrideWithValue(DemoSessionsIndex()),
      // Demo model catalog: /model must list models (merged-40 finding #4).
      modelCatalogProvider.overrideWithValue(const ModelCatalog(
        [ProviderOption('zai', 'Z.ai'), ProviderOption('openai', 'OpenAI')],
        [
          ModelOption('zai', 'glm-4.6', 'GLM-4.6',
              thoughtLevels: ['low', 'medium', 'high']),
          ModelOption('zai', 'glm-4.5-air', 'GLM-4.5 Air'),
          ModelOption('openai', 'gpt-5', 'GPT-5',
              thoughtLevels: ['low', 'high']),
        ],
      )),
      // Whole family: demo never reaches a real review hub.
      reviewProvider.overrideWith(DemoReviewController.new),
      // Demo mention catalog: bare "@" shows sessions + plugins + subagents.
      mentionCatalogProvider.overrideWithValue(const MentionCatalog(
        plugins: [
          MentionEntry('demo-plugin', 'demo-tools', description: 'Demo plugin'),
        ],
        sessions: [MentionEntry(demoSessionId, 'Drive the app')],
        subagents: [
          MentionEntry('demo-agent', 'researcher', description: 'Demo subagent'),
        ],
      )),
    ],
    listWorkspaces: () async => const WorkspaceList([
      WorkspaceEntry(
          workspacePath: '/demo', label: 'Demo workspace', kind: 'local', connectionState: 'connected'),
    ], activeWorkspaceKey: '/demo'),
    listProjects: () async => const [
      ProjectEntry(id: 'demo-p', hostId: 'demo', name: 'Demo project', roots: [], pinned: false),
    ],
  );
}
