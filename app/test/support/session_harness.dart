// Mount a real SessionScreen with real rows in it, so a row action can be
// tapped instead of reasoned about.
//
// Every session-screen test before this pumped a transport that delivered
// nothing, which meant any surface that only draws once the session has
// content was never in the tree. This harness closes that gap for row actions:
// the screen gets a controller, the controller gets a frame the app could
// actually receive, and the frame carries rows a row builder can act on.
//
// It is shared on purpose. The plan row, the bash row and every row action
// after them need the same three things (a container, a transport that can
// push, and the registry the screen publishes into), and a harness that only
// ever serves one test is a test with extra steps.
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/screens/session_pane_registry.dart';
import 'package:reev_app/screens/session_screen.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_state/reev_state.dart';

import 'frame_transport.dart';

class _Port implements ComposerPort {
  @override
  String newCommandId() => 'c1';
  @override
  Future<SendResult> sendText(SendTextRequest r) async =>
      const SendResult(SendOutcome.accepted);
  @override
  Future<void> stop(String s) async {}
  @override
  Future<List<FileHit>> searchFiles(String w, String q) async => [];
  @override
  Future<String> uploadAttachment(
          String id, String n, void Function(double) p) async =>
      'r';
}

/// A transport that can send commands, which is what the edit, fork and retry
/// controls are gated on. It records what the screen sent, so a test can assert
/// the command rather than the fact that a callback fired.
class CommandFrameTransport extends FrameTransport implements CommandTransport {
  final List<(String, String?, Map<String, dynamic>)> sent = [];

  @override
  Future<CommandAckResult> sendCommand({
    required String type,
    required String? sessionId,
    required Map<String, dynamic> payload,
    String? commandId,
    int? baseRevision,
  }) async {
    sent.add((type, sessionId, payload));
    return CommandAckResult(commandId ?? 'c1', 'accepted', baseRevision ?? 0);
  }
}

class SessionHarness {
  SessionHarness(this.container, this.transport, this.registry);
  final ProviderContainer container;
  final FrameTransport transport;
  final SessionPaneRegistry registry;

  /// Deliver [rows] to the screen as a snapshot frame and let it settle.
  Future<void> show(WidgetTester t, List<Row> rows) async {
    transport.push(rowsFrame(rows));
    await t.pump();
    await t.pump();
  }
}

/// Mount [SessionScreen] for [sessionId] with a transport a test can push to.
///
/// This deliberately leaves the composer's identity unset
/// (`activeComposerBaseProvider`), which means the screen draws NO composer at
/// all - not an empty one, not a disabled one, none. Most callers act on rows
/// and never notice. A test that asks anything about the composer must set the
/// identity first, the way composer_hit_test's `_mount` does:
///
/// ```dart
/// h.container.read(activeComposerBaseProvider.notifier).state = (
///   workspace: const WorkspaceKey('/w'),
///   scope: const ComposerScope('mobile', 'host', null),
/// );
/// ```
///
/// Two tests have already been written wrong here by asserting on a composer
/// that was never mounted, which passes for the wrong reason and keeps passing
/// after the behaviour under test is deleted. If a composer assertion is
/// `findsNothing`, set the identity and check it is `findsOneWidget` first.
Future<SessionHarness> mountSession(
  WidgetTester t, {
  String sessionId = 's1',
  bool readOnly = false,
  bool commands = false,
  List<Override> overrides = const [],
  /// The app's locale for the mounted screen. Defaults to English so every
  /// existing caller is unchanged; an Arabic caller asserts the catalog's own
  /// text rather than a stand-in.
  Locale locale = const Locale('en'),
}) async {
  final transport = commands ? CommandFrameTransport() : FrameTransport();
  final container = ProviderContainer(overrides: [
    conversationTransportProvider.overrideWithValue(transport),
    composerPortProvider.overrideWithValue(_Port()),
    // The screen's own wiring (host RPC, session pushes) is supplied by a test
    // that needs a surface mounted on top of it; everything else keeps the
    // defaults above.
    ...overrides,
  ]);
  addTearDown(() async {
    // Unmount before disposing: a container disposed under a live tree tears
    // providers down while the screen still listens, which fails in teardown
    // and looks like the test's own fault.
    await t.pumpWidget(const SizedBox());
    container.dispose();
  });
  await t.pumpWidget(UncontrolledProviderScope(
    container: container,
    child: MaterialApp(
      theme: ReevTheme.zaiDark(),
      locale: locale,
      supportedLocales: AppL10n.supportedLocales,
      localizationsDelegates: AppL10n.delegates,
      home: SessionScreen(sessionId: sessionId, readOnly: readOnly),
    ),
  ));
  await t.pump();
  await t.pump();
  return SessionHarness(
      container, transport, container.read(sessionPaneRegistryProvider));
}

/// A snapshot frame carrying [rows], in the shape the engine sends.
ConversationFrame rowsFrame(List<Row> rows) => ConversationFrame.snapshot(
      ConversationSnapshot(
        seq: 1,
        rows: RowsWindow(window: rows, totalCount: rows.length),
        rest: const {},
      ),
      toSeq: 1,
    );

Row turnHeaderRow({String turnId = 't1', String state = 'open'}) =>
    {'rowId': 1, 'kind': 'turnHeader', 'turnId': turnId, 'state': state};

Row userRow({String turnId = 't1', String text = 'run it', int rowId = 2}) =>
    {'rowId': rowId, 'kind': 'userInput', 'text': text, 'turnId': turnId};

/// A shell tool call. [workId] is what the output pane joins on, so a row
/// without one is the case where no output action may be offered.
///
/// [errorCode] is the engine's own code for a refusal it produced
/// (`permission.timeout`, `permission.denied`, `permission.cancelled`), which
/// the bridge copies onto the row's error object; `tool.failed` is what every
/// other failure carries, and what an engine that sent no code is given.
Row bashRow({
  required String toolCallId,
  String? workId,
  String status = 'running',
  String command = 'pnpm dev',
  int rowId = 3,
  String turnId = 't1',
  String? error,
  String errorCode = 'tool.failed',
}) =>
    {
      'rowId': rowId,
      'kind': 'toolCall',
      'toolCallId': toolCallId,
      'toolName': 'Bash',
      'status': error != null ? 'error' : status,
      'input': {'command': command},
      if (error != null) 'error': {'code': errorCode, 'message': error},
      if (workId != null) 'workId': workId,
      'turnId': turnId,
    };

/// An assistant reply, so the fork control has a row to sit on.
Row answerRow({int rowId = 4, String text = 'done', String turnId = 't1'}) =>
    {'rowId': rowId, 'kind': 'assistantText', 'text': text, 'turnId': turnId,
     'state': 'complete'};

/// A plan-guidance tool call. The plan card replaces the ordinary tool card
/// and its action opens a plan-detail tab, so this is the second row action the
/// harness serves.
Row planRow({
  String toolCallId = 'tc-plan',
  String markdown = '# Plan\n- ship it',
  int rowId = 3,
  String turnId = 't1',
}) =>
    {
      'rowId': rowId,
      'kind': 'toolCall',
      'toolCallId': toolCallId,
      'toolName': 'EnterPlanMode',
      'status': 'complete',
      'input': {'plan': markdown},
      'turnId': turnId,
    };

/// A tool call in a family that has no output pane, for the negative case.
///
/// It takes a work id on purpose: with one, the only thing keeping the output
/// action off this row is the family gate, so a test using it fails if that
/// gate is removed. Without one the work-id gate would hide the defect and the
/// test would pass for a reason it did not intend.
Row readFileRow({int rowId = 3, String turnId = 't1', String? workId}) => {
      'rowId': rowId,
      'kind': 'toolCall',
      'toolCallId': 'tc-read',
      'toolName': 'Read',
      'status': 'complete',
      'input': {'file_path': '/w/a.txt'},
      if (workId != null) 'workId': workId,
      'turnId': turnId,
    };
