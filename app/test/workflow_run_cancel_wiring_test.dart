// The digest's stop control is drawn only when SessionScreen hands it a callback
// (run_digest.dart:283-288), and that callback exists only when the transport can
// send a command (session_screen.dart, the resume/cancel slot). The earlier attempt
// at this test mounted the section over the harness's FrameTransport, which is not a
// websocket transport, so cancelWorkFn was null by design and the test proved
// nothing about the wiring.
//
// So this mounts SessionScreen over the app's real ReevWsConversationTransport on a
// fake socket, pushes a snapshot the wire assembler accepts (a running workflow run
// plus the tool call that launched it), and asserts the frame that leaves the app.
// The negative case is the point of the second test: a transport that cannot send a
// command must not draw the control, so nobody "fixes" the gate by drawing it always.
import 'dart:async';
import 'dart:convert';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/screens/session_screen.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_state/reev_state.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

import 'support/frame_transport.dart';
import 'support/session_harness.dart';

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

/// A socket that answers the way the hub does. The host rule it carries is the
/// argument-array decoder `args()` (reev-protocol/src/services_backend.rs:8-18), so a
/// call the app encodes wrongly is refused here rather than agreed with.
class _FakeSocket implements WsChannel {
  final frames = <Map<String, dynamic>>[];
  final _ctl = StreamController<String>();
  var _sub = 0;

  /// When set, `v4/command` answers with a refusal carrying [rejectMessage], which is
  /// what the hub sends when it will not do the thing (and the sentence the row has
  /// to show).
  var rejectCommands = false;
  String rejectMessage = '';

  @override
  Stream<String> get messages => _ctl.stream;

  @override
  void send(String text) {
    final m = jsonDecode(text) as Map<String, dynamic>;
    frames.add(m);
    final id = m['id'];
    final method = m['method'] as String;
    final params = m['params'];
    switch (method) {
      case 'v4/hello':
        _ok(id, {
          'kind': 'hello',
          'protocolVersion': 3,
          'connectionId': 'c1',
          'clientMode': 'web-remote-replayable',
          'deliveryProfile': 'replayable',
          'serverTime': 1,
          'capabilities': <String, Object?>{},
          'auth': <String, Object?>{},
        });
      case 'v4/initialize':
        _ok(id, {'ok': true, 'clientId': 'c1', 'protocolVersion': 3});
      case 'v4/ping':
        _ok(id, {'serverTime': 1});
      case 'v4/conversation/subscribe':
        _sub++;
        _ok(id, {
          'ack': {
            'subscriptionId': 'sub-$_sub',
            'logEpoch': 'e1',
            'mode': 'snapshot',
          }
        });
      case 'v4/command':
        final env = params as Map;
        _ok(id, {
          'commandId': env['commandId'],
          'status': rejectCommands ? 'rejected' : 'accepted',
          'revisionAtDecision': 1,
          if (rejectCommands) 'reasonCode': 'fault.workflow.runGone',
          if (rejectCommands) 'message': rejectMessage,
        });
      default:
        if (method.startsWith('host/') && _argsOf(params) == null) {
          _err(id, 'proto.invalidPayload', 'params must be an argument array');
          return;
        }
        _ok(id, <String, Object?>{});
    }
  }

  /// `services_backend.rs::args`, verbatim in behaviour.
  List<Object?>? _argsOf(Object? p) {
    if (p == null) return const [];
    if (p is List) return p;
    if (p is Map) {
      final inner = p['args'];
      if (inner is List) return inner;
      if (p.isEmpty) return const [];
    }
    return null;
  }

  /// Push a v4 conversation frame, in the envelope shape the Rust encoder produces
  /// (wire_assembler.dart `_completeKeys`).
  void pushSnapshot(Map<String, dynamic> snapshot) {
    const topic = 'conversation/s1';
    final sub = 'sub-$_sub';
    _ctl.add(jsonEncode({
      'event': 'v4/conversation/frame',
      'payload': {
        'wireVersion': 1,
        'kind': 'complete',
        'deliveryKind': 'initial',
        'logicalFrameId': 'f1',
        'logicalFrameOrdinal': 1,
        'topic': topic,
        'subscriptionId': sub,
        'frame': {
          'topic': topic,
          'subscriptionId': sub,
          'fromSeq': 0,
          'toSeq': 1,
          'sentAt': 1,
          'payload': {'kind': 'snapshot', 'snapshot': snapshot},
        },
      },
    }));
  }

  void _ok(Object? id, Object? result) =>
      _ctl.add(jsonEncode({'id': id, 'result': result}));

  void _err(Object? id, String code, String message) => _ctl.add(
      jsonEncode({'id': id, 'error': {'code': code, 'message': message}}));

  @override
  Future<void> close() async => _ctl.close();
}

/// A snapshot the client validator accepts (wire_assembler.dart:461-482), carrying a
/// running workflow run and the tool call that launched it. The digest row is not a
/// wire row kind: the controller synthesizes it from `workflowRuns.runs` keyed by the
/// launching row's toolCallId (state_session_controller.dart:2124-2171), so both halves
/// have to be here or there is no digest to press.
Map<String, dynamic> _snapshot() => {
      'protocolVersion': 1,
      'sessionId': 's1',
      'logEpoch': 'e1',
      'seq': 1,
      'revision': 0,
      'rows': {
        'window': [
          {
            'rowId': 1,
            'kind': 'toolCall',
            'toolCallId': 'tc-wf',
            'toolName': 'Workflow',
            'status': 'running',
            'input': {'name': 'nightly'},
            'turnId': 't1',
          },
        ],
        'totalCount': 1,
      },
      'control': <String, Object?>{},
      'availability': <String, Object?>{},
      'inputRouting': <String, Object?>{},
      'meta': {'title': 's', 'titleSource': 'default'},
      'config': <String, Object?>{},
      'usage': <String, Object?>{},
      'queue': <String, Object?>{},
      'pendingInteractions': <Object?>[],
      'pendingCommands': <Object?>[],
      'backgroundWorks': <Object?>[],
      'workflowRuns': {
        'runs': [
          {
            'runId': 'run-7',
            'status': 'running',
            'toolCallId': 'tc-wf',
            'nodes': <Object?>[],
            'actors': <Object?>[],
          }
        ]
      },
    };

Future<(ReevWsClient, _FakeSocket)> _connected() async {
  final socket = _FakeSocket();
  final client = ReevWsClient(
    ReevWsConfig(uri: Uri.parse('ws://127.0.0.1:9/hub'), token: 't', clientId: 'c'),
    connector: (uri, headers) async => socket,
  );
  await client.ensureConnected();
  return (client, socket);
}

Future<ProviderContainer> _mount(
    WidgetTester t, ConversationTransport transport) async {
  final container = ProviderContainer(overrides: [
    conversationTransportProvider.overrideWithValue(transport),
    composerPortProvider.overrideWithValue(_Port()),
  ]);
  addTearDown(() async {
    await t.pumpWidget(const SizedBox());
    container.dispose();
  });
  await t.pumpWidget(UncontrolledProviderScope(
    container: container,
    child: MaterialApp(
      theme: ReevTheme.zaiDark(),
      locale: const Locale('en'),
      supportedLocales: AppL10n.supportedLocales,
      localizationsDelegates: AppL10n.delegates,
      home: const SessionScreen(sessionId: 's1'),
    ),
  ));
  await t.pump();
  await t.pump();
  return container;
}

void main() {
  // The reading position is process-wide, so one test's scroll offset would
  // be the next test's starting point. Start every test from the top.
  setUp(() => TimelineScrollMemory.shared.clear());
  setUpAll(loadReevTestFonts);

  testWidgets('the stop control sends cancelBackgroundWork with the runId as workId',
      (t) async {
    phoneWindow(t);
    final (client, socket) = await _connected();
    await _mount(t, ReevWsConversationTransport(client));

    socket.pushSnapshot(_snapshot());
    // Not pumpAndSettle: a live run's digest animates while it runs, so settling
    // never happens. A few pumps is enough for the frame to land and the row to build.
    for (var i = 0; i < 5; i++) {
      await t.pump(const Duration(milliseconds: 50));
    }

    expect(find.byKey(const Key('workflow-run-digest-run-7')), findsOneWidget,
        reason: 'the digest has to be on screen, or the assertion below is vacuous');
    expect(find.byKey(const Key('workflow-digest-cancel')), findsOneWidget,
        reason: 'a running run over a transport that can send commands offers stop');

    await t.tap(find.byKey(const Key('workflow-digest-cancel')));
    await t.pump();
    await t.pump();

    final sent = socket.frames.where((m) => m['method'] == 'v4/command').toList();
    expect(sent, isNotEmpty, reason: 'the press has to reach the wire');
    final env = sent.last['params'] as Map;
    expect(env['type'], 'cancelBackgroundWork');
    expect((env['payload'] as Map)['workId'], 'run-7');
    expect(env['sessionId'], 's1');

    // The socket client keeps a ping timer; the binding refuses to end a test with one
    // pending, so it goes here rather than in a teardown that runs after that check.
    // SessionScreen schedules a 400ms follow-up-mode push from initState
    // (followup_sync.dart:17). It has to fire while the screen is still mounted (it
    // reads a provider), and the binding refuses to end a test with it pending.
    await t.pump(const Duration(milliseconds: 500));
    await t.pumpWidget(const SizedBox());
    client.dispose();
  });

  testWidgets('a transport that cannot send a command draws no stop control',
      (t) async {
    phoneWindow(t);
    // The harness transport is a plain ConversationTransport with commands off. The
    // digest is the same one the first test draws - the run projection plus the tool
    // call that launched it - so the only thing missing is the capability.
    final h = await mountSession(t);
    final rows = <Row>[
      turnHeaderRow(),
      {
        'rowId': 1,
        'kind': 'toolCall',
        'toolCallId': 'tc-wf',
        'toolName': 'Workflow',
        'status': 'running',
        'input': {'name': 'nightly'},
        'turnId': 't1',
      },
    ];
    h.transport.push(ConversationFrame.snapshot(
      ConversationSnapshot(
        seq: 1,
        rows: RowsWindow(window: rows, totalCount: rows.length),
        workflowRuns: {
          'runs': [
            {
              'runId': 'run-7',
              'status': 'running',
              'toolCallId': 'tc-wf',
              'nodes': <Object?>[],
              'actors': <Object?>[],
            }
          ]
        },
        rest: const {},
      ),
      toSeq: 1,
    ));
    await t.pump();
    await t.pump();

    expect(find.byKey(const Key('workflow-run-digest-run-7')), findsOneWidget,
        reason: 'the same digest, so the absence below is about the transport');
    expect(find.byKey(const Key('workflow-digest-cancel')), findsNothing,
        reason: 'the gate is the transport capability, not the run status');
  });

  testWidgets('a refused stop says so, and the control is live again', (t) async {
    phoneWindow(t);
    final (client, socket) = await _connected();
    socket
      ..rejectCommands = true
      ..rejectMessage = 'That run already finished.';
    await _mount(t, ReevWsConversationTransport(client));

    socket.pushSnapshot(_snapshot());
    for (var i = 0; i < 5; i++) {
      await t.pump(const Duration(milliseconds: 50));
    }

    await t.tap(find.byKey(const Key('workflow-digest-cancel')));
    await t.pump();
    await t.pump();

    // The host's own sentence, on the card, next to the run it applies to.
    expect(find.byKey(const Key('workflow-digest-cancel-refusal')), findsOneWidget);
    expect(find.text('That run already finished.'), findsOneWidget);

    // And the control is pressable again: a second press reaches the wire. Before
    // this fix the button stayed disabled for the rest of the run's life.
    await t.tap(find.byKey(const Key('workflow-digest-cancel')));
    await t.pump();
    await t.pump();
    expect(socket.frames.where((m) => m['method'] == 'v4/command').length, 2);

    await t.pump(const Duration(milliseconds: 500));
    await t.pumpWidget(const SizedBox());
    client.dispose();
  });
}
