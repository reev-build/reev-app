// An empty session used to be a blank page with nothing to start from. The
// reference draws its suggested prompts inside the session draft
// (SessionPane.tsx:6641-6655 at upstream zai-org/ZCode 4.2.0, past our copy's end); ours renders the same chips in the timeline's
// empty state. They cannot live in the composer slot: there the pane's overlay
// stack swallows the tap, and under the card they lift the composer by their
// own height on every new session, which keyboard_inset_test guards.
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/screens/active_composer_base.dart';
import 'package:reev_app/screens/session_screen.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_state/reev_state.dart';
import 'package:reev_session_pane/reev_session_pane.dart';
import 'package:reev_timeline_rows/reev_timeline_rows.dart' show ReevOpeningIndicator;
import 'support/session_harness.dart' show rowsFrame;

class _Transport implements ConversationTransport {
  void Function(String, ConversationFrame)? _onFrame;

  /// The snapshot the engine would send. Until it is delivered the session is
  /// still opening, which is a state this screen now draws.
  void push(ConversationFrame frame) => _onFrame?.call('s1', frame);

  @override
  Future<SubscribeAck> subscribe(String sessionId,
      {int? sinceSeq,
      bool forceSnapshot = false,
      required void Function(String, ConversationFrame) onFrame}) async {
    _onFrame = onFrame;
    return SubscribeAck('sub1');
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

void main() {
  // The reading position is process-wide, so one test's scroll offset would
  // be the next test's starting point. Start every test from the top.
  setUp(() => TimelineScrollMemory.shared.clear());
  setUpAll(loadReevTestFonts);

  testWidgets('an empty session offers the suggested prompts, and a chip fills the draft',
      (t) async {
    t.view.physicalSize = const Size(412, 915) * 2;
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);

    final transport = _Transport();
    final c = ProviderContainer(overrides: [
      conversationTransportProvider.overrideWithValue(transport),
      composerPortProvider.overrideWithValue(_Port()),
    ]);
    addTearDown(c.dispose);
    c.read(activeComposerBaseProvider.notifier).state = (
      workspace: const WorkspaceKey('/w'),
      scope: const ComposerScope('ns', 'host', 'p'),
    );

    await t.pumpWidget(UncontrolledProviderScope(
      container: c,
      child: MaterialApp(
        theme: ReevTheme.zaiDark(),
        locale: const Locale('en'),
        supportedLocales: AppL10n.supportedLocales,
        localizationsDelegates: AppL10n.delegates,
        builder: (ctx, child) => MediaQuery(
            data: MediaQuery.of(ctx).copyWith(disableAnimations: true),
            child: child!),
        home: const Scaffold(
          resizeToAvoidBottomInset: false,
          body: SessionScreen(sessionId: 's1'),
        ),
      ),
    ));
    await t.pump();
    await t.pump(const Duration(milliseconds: 300));

    // No snapshot yet: the session is opening, and the pane says so instead of
    // drawing the empty block. Asserting this half is the point - the test used
    // to ask for prompts on a session that had received nothing.
    expect(find.byType(ReevOpeningIndicator), findsOneWidget,
        reason: 'an opening session shows the opening indicator');
    expect(find.byKey(const ValueKey('session.suggestions')), findsNothing,
        reason: 'the prompts belong to a session that has been read');

    // The same empty acknowledged snapshot the engine sends, then the prompts.
    transport.push(rowsFrame(const []));
    await t.pump();
    await t.pump();

    expect(find.byType(ReevOpeningIndicator), findsNothing,
        reason: 'the indicator is an opening state, not a permanent one');
    final chips = find.byKey(const ValueKey('session.suggestions'));
    expect(chips, findsOneWidget, reason: 'an empty session is not blank');

    // A chip fills the draft through the same insert bus the home screen uses,
    // so the tap has to reach the chip, not the pane's overlay.
    final label =
        ReevL10n.of(t.element(chips)).homeSuggestionWeeklySummaryLabel;
    await t.tap(find.byKey(ValueKey('suggested.prompt.$label')));
    await t.pump();
    final field = t.widget<TextField>(find.byType(TextField));
    expect(field.controller!.text, isNotEmpty,
        reason: 'the chip inserts its prompt into the composer');
    expect(t.takeException(), isNull);
  });
}
