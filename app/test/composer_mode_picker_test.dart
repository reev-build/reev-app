// The composer's access control has to reach the composer draft, not only the
// session.
//
// The send freezes mode and planEnabled from the draft at submit
// (packages/reev_composer/lib/src/flow.dart, `final submitted = draft;`), so a
// pick that lives only on the session is a pick the next send never carries:
// before the prewarm reports a revision there is nothing for setMode to CAS
// on, and the draft keeps saying what it said before while the control shows
// something else.
//
// Two surfaces, one red each:
//  - home, before the prewarmed draft session reports a revision;
//  - a session whose snapshot carries no revision.
// Neither may send a mode command (there is nothing to commit against), both
// must leave the pick in the draft, and both controls must show the pick the
// draft carries.
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/bootstrap.dart' show HomeAccessControl;
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/screens/active_composer_base.dart';
import 'package:reev_app/screens/home_screen.dart';
import 'package:reev_app/screens/session_screen.dart';
import 'package:reev_app/shell/app_state.dart';
import 'package:reev_app/shell/services.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_session_pane/reev_session_pane.dart'
    show AccessModeDropdown, ApprovalMode, TimelineScrollMemory;
import 'package:reev_state/reev_state.dart';

import 'support.dart';
import 'support/session_harness.dart' show rowsFrame, userRow;

/// The composer scope the app uses for one workspace (`ComposerScope('mobile',
/// host, projectId)`): home and the session screen share it, which is why the
/// draft is the one place a pick can be read back from.
const _scope = ComposerScope('mobile', 'host', null);

({WorkspaceKey workspace, ComposerScope scope}) _base() =>
    (workspace: const WorkspaceKey('/w'), scope: _scope);

/// A WS transport, so the screen's mode command is wired at all.
///
/// The app sends switchCollaborationMode only when the transport is the WS one
/// (session_screen.dart, `modeCommandFn`); a transport that cannot send would
/// make "nothing went out" pass for the wrong reason.
class _WsTransport extends ReevWsConversationTransport {
  _WsTransport()
      : super(ReevWsClient(
          ReevWsConfig(
              uri: Uri.parse('wss://example.invalid/ws'),
              token: 't',
              clientId: 'c'),
          connector: (uri, headers) =>
              throw StateError('offline test transport'),
        ));

  final sent = <(String, String?, Map<String, dynamic>)>[];
  void Function(String, ConversationFrame)? _onFrame;

  @override
  Future<SubscribeAck> subscribe(String sessionId,
      {int? sinceSeq,
      bool forceSnapshot = false,
      required void Function(String, ConversationFrame) onFrame}) async {
    _onFrame = onFrame;
    return SubscribeAck('sub-$sessionId');
  }

  @override
  Future<void> unsubscribe(String id) async {}
  @override
  Future<void> recover(String id, {required int fromSeq}) async {}
  @override
  Future<List<Row>> rowsRange(String sessionId,
          {required int beforeRowId, required int limit}) async =>
      [];

  void push(ConversationFrame frame) => _onFrame?.call('sub-s1', frame);

  @override
  Future<CommandAckResult> sendCommand({
    required String type,
    required String? sessionId,
    required Map<String, dynamic> payload,
    String? commandId,
    int? baseRevision,
    String? baseLogEpoch,
    bool checkBase = true,
  }) async {
    sent.add((type, sessionId, payload));
    return CommandAckResult(commandId ?? 'c1', 'accepted', baseRevision ?? 0);
  }
}

ReevComposerCommands _cmds(ReevWsConversationTransport tr) =>
    ReevComposerCommands(tr,
        attachments: (id) => throw StateError('no attachments in test'));

/// Home's composition, with the real access control in it.
class _HomeProbe extends ConsumerWidget {
  const _HomeProbe();
  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final base = ref.watch(activeComposerBaseProvider)!;
    final draftSid = ref.watch(draftSessionProvider).valueOrNull;
    return HomeScreen(
      composerKey: ComposerKey(base.workspace, base.scope, draftSid),
      accessControl: const HomeAccessControl(),
    );
  }
}

Widget _app(Widget home) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      locale: const Locale('en'),
      supportedLocales: AppL10n.supportedLocales,
      localizationsDelegates: AppL10n.delegates,
      home: home,
    );

Future<void> _pickPlan(WidgetTester t) async {
  await t.tap(find.byKey(const Key('access-mode')));
  await t.pump(const Duration(milliseconds: 300));
  await t.tap(find.byKey(const Key('access-option-plan')));
  await t.pump(const Duration(milliseconds: 300));
  await t.pump(const Duration(milliseconds: 500));
}

void main() {
  // The reading position is process-wide, so one test's scroll offset would
  // be the next test's starting point. Start every test from the top.
  setUp(() => TimelineScrollMemory.shared.clear());
  setUpAll(loadReevTestFonts);

  testWidgets('home: the pick lands in the composer draft, and no mode command '
      'goes out before the prewarm has a revision', (t) async {
    final tr = _WsTransport();
    final container = ProviderContainer(overrides: [
      localeProvider.overrideWith((_) => const Locale('en')),
      activeWorkspaceIdProvider.overrideWith((_) => 'ws-1'),
      composerCommandsProvider.overrideWithValue(_cmds(tr)),
      composerPortProvider.overrideWithValue(FakePort()),
      conversationTransportProvider.overrideWithValue(tr),
      activeComposerBaseProvider.overrideWith((_) => _base()),
    ]);
    addTearDown(container.dispose);

    await t.pumpWidget(UncontrolledProviderScope(
        container: container,
        child: _app(const Scaffold(body: _HomeProbe()))));
    for (var i = 0; i < 6; i++) {
      await t.pump(const Duration(milliseconds: 100));
    }
    final draftSid = container.read(draftSessionProvider).valueOrNull;
    expect(draftSid, startsWith('draft-'),
        reason: 'the prewarmed draft session exists');
    expect(container.read(conversationProvider(draftSid!)).snapshot?.revision,
        isNull, reason: 'and it has no revision yet: nothing to CAS on');

    await _pickPlan(t);

    final draft = container.read(composerDraftProvider(_scope));
    expect(draft.mode, 'plan',
        reason: 'the draft is what the send freezes, so the pick has to be in it');
    expect(draft.planEnabled, isTrue,
        reason: 'plan travels as its own flag beside the mode');
    expect(
        t.widget<AccessModeDropdown>(find.byKey(const Key('access-mode'))).current,
        ApprovalMode.plan,
        reason: 'the control shows the pick the draft carries');
    expect(tr.sent.map((c) => c.$1), ['createSession'],
        reason: 'no revision means no switchCollaborationMode, only the prewarm');
  });

  // Row 18 says one tap on Full access takes effect with no confirmation. It
  // does not: the composer's control is AccessModeDropdown, whose _open applies
  // showFullAccessConfirm before it ever calls onSelected
  // (access_mode_menu.dart:118-131), which is the reference's own gate
  // (V4ComposerModeControls.tsx:64-70 useYoloModeConfirmation, drawn in the
  // ConfirmDialog shape at ConfirmDialog.tsx:135-211). The row's evidence read
  // _onModeSelected, one layer below the gate. This test pins the behaviour that
  // is already there, including that exactly one confirmation appears - a second
  // gate added on top would show two.
  testWidgets('picking Full access asks first, and the pick lands only after '
      'the acknowledgement', (t) async {
    t.view.physicalSize = const Size(412 * 2, 915 * 2);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);

    final tr = _WsTransport();
    final container = ProviderContainer(overrides: [
      conversationTransportProvider.overrideWithValue(tr),
      composerPortProvider.overrideWithValue(FakePort()),
      activeComposerBaseProvider.overrideWith((_) => _base()),
    ]);
    addTearDown(() async {
      await t.pumpWidget(const SizedBox());
      container.dispose();
    });

    await t.pumpWidget(UncontrolledProviderScope(
        container: container,
        child: _app(const Scaffold(
            resizeToAvoidBottomInset: false,
            body: SessionScreen(sessionId: 's1')))));
    await t.pump();
    tr.push(rowsFrame([userRow()]));
    await t.pump();
    await t.pump();

    await t.tap(find.byKey(const Key('access-mode')));
    await t.pump(const Duration(milliseconds: 300));
    await t.tap(find.byKey(const Key('access-option-yolo')));
    await t.pump(const Duration(milliseconds: 300));

    expect(find.byKey(const Key('yolo-confirm-cta')), findsOneWidget,
        reason: 'entering full access is confirmed first');
    expect(container.read(composerDraftProvider(_scope)).mode, isNot('yolo'),
        reason: 'nothing is applied before the acknowledgement');

    await t.tap(find.byKey(const Key('yolo-confirm-ack')));
    await t.pump();
    expect(t.widget<Checkbox>(find.byKey(const Key('yolo-confirm-ack'))).value,
        isTrue,
        reason: 'the acknowledgement is what enables the confirm');
    await t.ensureVisible(find.byKey(const Key('yolo-confirm-cta')));
    await t.pump();
    await t.tap(find.byKey(const Key('yolo-confirm-cta')));
    await t.pump(const Duration(milliseconds: 400));
    await t.pump();

    expect(find.byKey(const Key('yolo-confirm-cta')), findsNothing,
        reason: 'one confirmation, and it is closed');
    expect(container.read(composerDraftProvider(_scope)).mode, 'yolo',
        reason: 'after the confirmation the pick lands like any other');
  });

  testWidgets('session: a pick on a snapshot with no revision stays in the '
      'draft, and no mode command goes out', (t) async {
    t.view.physicalSize = const Size(412 * 2, 915 * 2);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);

    final tr = _WsTransport();
    final container = ProviderContainer(overrides: [
      conversationTransportProvider.overrideWithValue(tr),
      composerPortProvider.overrideWithValue(FakePort()),
      activeComposerBaseProvider.overrideWith((_) => _base()),
    ]);
    addTearDown(() async {
      await t.pumpWidget(const SizedBox());
      container.dispose();
    });

    await t.pumpWidget(UncontrolledProviderScope(
        container: container,
        child: _app(const Scaffold(
            resizeToAvoidBottomInset: false,
            body: SessionScreen(sessionId: 's1')))));
    await t.pump();
    tr.push(rowsFrame([userRow()]));
    await t.pump();
    await t.pump();
    expect(container.read(conversationProvider('s1')).snapshot, isNotNull,
        reason: 'the session has a snapshot');
    expect(container.read(conversationProvider('s1')).snapshot?.revision, isNull,
        reason: 'and it carries no revision: setMode has nothing to CAS on');

    await _pickPlan(t);

    final draft = container.read(composerDraftProvider(_scope));
    expect(draft.mode, 'plan',
        reason: 'the draft is what the send freezes, so the pick has to be in it');
    expect(draft.planEnabled, isTrue,
        reason: 'plan travels as its own flag beside the mode');
    expect(
        t.widget<AccessModeDropdown>(find.byKey(const Key('access-mode'))).current,
        ApprovalMode.plan,
        reason: 'the control shows the pick the draft carries');
    expect(tr.sent.where((c) => c.$1 == 'switchCollaborationMode'), isEmpty,
        reason: 'a session with no revision cannot commit a mode switch');
  });
}
