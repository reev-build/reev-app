// The display mode has to work at the mount the app uses, not only on a bare
// panel in the package's harness. This drives the real SessionScreen: the
// scope it builds, the panel it puts in the tree, and the write-through from
// the panel's menu back to the screen's controller.
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/screens/session_screen.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_state/reev_state.dart';
import 'package:reev_timeline_rows/reev_timeline_rows.dart';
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

Future<(ProviderContainer, FrameTransport)> pumpScreen(WidgetTester t) async {
  phoneWindow(t);
  final transport = FrameTransport();
  final c = ProviderContainer(overrides: [
    conversationTransportProvider.overrideWithValue(transport),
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
      builder: (ctx, child) => MediaQuery(
          data: MediaQuery.of(ctx)
              .copyWith(disableAnimations: true, size: const Size(360, 640)),
          child: child!),
      home: const SessionScreen(sessionId: 's1'),
    ),
  ));
  await t.pump(); // initState's post-frame set lands
  return (c, transport);
}

/// The card's working indicator animates for as long as the session runs, so
/// settle never returns once the panel is expanded. Pump fixed frames.
Future<void> settle(WidgetTester t) async {
  await t.pump();
  await t.pump(const Duration(milliseconds: 400));
}

Finder capsule() => find.byKey(const Key('status-capsule'));
Finder card() => find.byKey(const Key('status-collapse'));

ReevStatusDisplayModeController controllerOf(WidgetTester t) =>
    t.widget<ReevStatusDisplayModeScope>(find.byType(ReevStatusDisplayModeScope))
        .notifier!;

void main() {
  // The reading position is process-wide, so one test's scroll offset would
  // be the next test's starting point. Start every test from the top.
  setUp(() => TimelineScrollMemory.shared.clear());
  setUpAll(loadReevTestFonts);

  testWidgets('a plan frame puts the status panel in the real mount',
      (t) async {
    final (_, transport) = await pumpScreen(t);

    // No content yet: the panel is deliberately absent.
    expect(find.byType(ReevStatusDisplayModeScope), findsNothing);

    transport.push(planFrame());
    await t.pump();
    await t.pump(const Duration(milliseconds: 50));

    expect(find.byType(ReevStatusDisplayModeScope), findsOneWidget);
    expect(capsule(), findsOneWidget);
  });

  testWidgets('the screen hands the panel its controller, and the mode opens it',
      (t) async {
    final (_, transport) = await pumpScreen(t);
    transport.push(planFrame());
    await settle(t);

    final controller = controllerOf(t);
    expect(controller.mode, ReevStatusDisplayMode.auto);
    expect(capsule(), findsOneWidget);

    controller.mode = ReevStatusDisplayMode.expanded;
    await settle(t);
    expect(card(), findsOneWidget);
    expect(capsule(), findsNothing);
  });

  testWidgets('the panel menu writes back to the screen controller', (t) async {
    final (_, transport) = await pumpScreen(t);
    transport.push(planFrame());
    await settle(t);
    final controller = controllerOf(t);
    controller.mode = ReevStatusDisplayMode.expanded;
    await settle(t);

    await t.tap(find.byKey(const Key('status-display-menu')));
    await settle(t);
    // The key is on the item's label, so tap the item that owns it.
    await t.tap(find.ancestor(
      of: find.byKey(const Key('status-display-mode-collapsed')),
      matching: find.byType(CheckedPopupMenuItem<ReevStatusDisplayMode>),
    ));
    await settle(t);

    expect(controller.mode, ReevStatusDisplayMode.collapsed);
    expect(capsule(), findsOneWidget);
  });

  testWidgets('collapsed at the real mount is not a lock', (t) async {
    final (_, transport) = await pumpScreen(t);
    transport.push(planFrame());
    await settle(t);
    controllerOf(t).mode = ReevStatusDisplayMode.collapsed;
    await settle(t);
    expect(capsule(), findsOneWidget);

    await t.tap(capsule());
    await settle(t);
    expect(card(), findsOneWidget);
  });
}
