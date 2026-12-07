// The screen publishes its live pane state for the side pane to find, and it
// takes it back when it goes away. A leaked listenable is the defect that
// never shows in a suite and always shows after an hour of use: the closed
// sessions keep rebuilding rows nobody is looking at.
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/screens/session_pane_registry.dart';
import 'package:reev_app/screens/session_screen.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_state/reev_state.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

import 'support/frame_transport.dart';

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

  Future<(ProviderContainer, SessionPaneRegistry)> pump(
      WidgetTester t, Widget home) async {
    final c = ProviderContainer(overrides: [
      conversationTransportProvider.overrideWithValue(FrameTransport()),
      composerPortProvider.overrideWithValue(_Port()),
    ]);
    addTearDown(c.dispose);
    await t.pumpWidget(UncontrolledProviderScope(
      container: c,
      child: MaterialApp(
        theme: ReevTheme.zaiDark(),
        locale: const Locale('en'),
        supportedLocales: AppL10n.supportedLocales,
        localizationsDelegates: AppL10n.delegates,
        home: home,
      ),
    ));
    await t.pump();
    return (c, c.read(sessionPaneRegistryProvider));
  }

  testWidgets('an open screen registers, and a closed one takes it back',
      (t) async {
    final (_, registry) = await pump(t, const SessionScreen(sessionId: 's1'));
    expect(registry.of('s1'), isNotNull);
    expect(registry.length, 1);

    await t.pumpWidget(const SizedBox());
    await t.pump();
    expect(registry.of('s1'), isNull);
    expect(registry.length, 0,
        reason: 'a closed session must leave nothing behind');
  });

  testWidgets('two open sessions are two entries, not one collision',
      (t) async {
    final (_, registry) = await pump(
      t,
      const Column(children: [
        Expanded(child: SessionScreen(sessionId: 's1')),
        Expanded(child: SessionScreen(sessionId: 's2')),
      ]),
    );
    expect(registry.length, 2);
    expect(registry.of('s1'), isNotNull);
    expect(registry.of('s2'), isNotNull);
  });
}
