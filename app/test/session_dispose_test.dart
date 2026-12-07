// Leaving a session with the back button disposes SessionScreen inside the
// build/layout phase. The dispose-time clear of activeSessionIdProvider must
// be deferred (post-frame, mirroring the post-frame set in initState), not
// attempted synchronously: Riverpod refuses provider writes during the
// widget tree's build phase.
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

class _Transport implements ConversationTransport {
  @override
  Future<SubscribeAck> subscribe(String sessionId,
      {int? sinceSeq,
      bool forceSnapshot = false,
      required void Function(String, ConversationFrame) onFrame}) async {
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

  testWidgets('disposing the session screen clears the active session id',
      (t) async {
    final c = ProviderContainer(overrides: [
      conversationTransportProvider.overrideWithValue(_Transport()),
      composerPortProvider.overrideWithValue(_Port()),
    ]);
    addTearDown(c.dispose);

    Widget app(Widget home) => UncontrolledProviderScope(
          container: c,
          child: MaterialApp(
            theme: ReevTheme.zaiDark(),
            locale: const Locale('en'),
            supportedLocales: AppL10n.supportedLocales,
            localizationsDelegates: AppL10n.delegates,
            builder: (ctx, child) => MediaQuery(
                data: MediaQuery.of(ctx).copyWith(disableAnimations: true),
                child: child!),
            home: home,
          ),
        );

    await t.pumpWidget(app(const SessionScreen(sessionId: 's1')));
    await t.pump(); // initState's post-frame set lands
    expect(c.read(activeSessionIdProvider), 's1');

    // Back button: the screen is disposed while the new tree builds.
    await t.pumpWidget(app(const Scaffold(body: SizedBox())));
    expect(t.takeException(), isNull);
    await t.pump(); // dispose's deferred clear lands
    expect(t.takeException(), isNull);
    expect(c.read(activeSessionIdProvider), isNull);

    // Tear down providers now so no repo/controller timer outlives the tree.
    await t.pumpWidget(const SizedBox());
    c.dispose();
    await t.pump();
    expect(t.takeException(), isNull);
  });
}
