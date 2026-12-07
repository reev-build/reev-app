// The soft keyboard must not cover the composer. workspace_shell sets
// resizeToAvoidBottomInset: false, so nothing lifts the composer for us: the
// session screen has to add MediaQuery.viewInsetsOf(context).bottom itself.
// Without it the keyboard sits on top of the field the user is typing into,
// in portrait and landscape alike.
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/screens/active_composer_base.dart';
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

  for (final orientation in ['portrait', 'landscape']) {
    testWidgets('the composer stays above the keyboard, $orientation', (t) async {
      final size = orientation == 'portrait' ? const Size(412, 915) : const Size(915, 412);
      t.view.physicalSize = size * 2;
      t.view.devicePixelRatio = 2;
      addTearDown(t.view.reset);
      const inset = 300.0;
      t.view.viewInsets = const FakeViewPadding(bottom: inset * 2);
      addTearDown(() => t.view.resetViewInsets());

      final c = ProviderContainer(overrides: [
        conversationTransportProvider.overrideWithValue(_Transport()),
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
          // workspace_shell wraps the session in a Scaffold with
          // resizeToAvoidBottomInset: false, so nothing lifts the composer for
          // us and the screen has to do it itself. The test mirrors that.
          home: const Scaffold(
            resizeToAvoidBottomInset: false,
            body: SessionScreen(sessionId: 's1'),
          ),
        ),
      ));
      await t.pump();
      await t.pump(const Duration(milliseconds: 300));

      final composer = find.byType(ReevComposerView);
      expect(composer, findsOneWidget, reason: 'the composer is mounted');
      final rect = t.getRect(composer);
      final mq = MediaQuery.of(t.element(find.byType(ReevComposerView)));
      expect(mq.viewInsets.bottom, 0,
          reason: 'the scaffold has already taken the inset out of the body');
      final allowed = size.height - inset;
      expect(rect.bottom, lessThanOrEqualTo(allowed + 0.5),
          reason: 'the composer sits above the keyboard, $orientation');
      if (orientation == 'portrait') {
        // The regression guard: portrait keeps the 10px below the input. The
        // 10 is ours, measured from the reference dock's spacing; the line I
        // once cited for it (ConversationComposer.tsx:2283-2287) is the
        // session-owned media Blob path and says nothing about the dock.
        expect(rect.bottom, closeTo(605.0, 0.5));
        expect(rect.height, closeTo(113.0, 0.5));
      } else {
        // The slot is 112 tall and the box wants 113: the float padding goes
        // first, then the box keeps its one-line height and overlaps upward by
        // the pixel that is left, rather than collapsing.
        expect(rect.bottom, closeTo(112.0, 0.5));
        expect(rect.height, greaterThanOrEqualTo(113.0 - 0.5));
        expect(rect.top, lessThan(4.0),
            reason: 'the padding is dropped and the box overlaps, not shrinks');
      }
      expect(t.takeException(), isNull,
          reason: 'no overflow was reported, $orientation');

      await t.pumpWidget(const SizedBox());
      c.dispose();
      await t.pump();
    });
  }
}
