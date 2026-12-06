import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_timeline_rows/reev_timeline_rows.dart';
import 'host.dart';

/// The panel opens the way the display mode says, and a mode is never a lock:
/// every state it can open in is still a state the reader can leave.
Widget app(Widget child, {bool rtl = false, ReevStatusDisplayModeController? c}) {
  final panel =
      c == null ? child : ReevStatusDisplayModeScope(controller: c, child: child);
  return hostApp(
    theme: ReevTheme.zaiLight(),
    locale: Locale(rtl ? 'ar' : 'en'),
    builder: (context, inner) => Directionality(
      textDirection: rtl ? TextDirection.rtl : TextDirection.ltr,
      child: inner!,
    ),
    home: Scaffold(
      body: Align(
        alignment: Alignment.topCenter,
        child: SizedBox(width: 360, child: panel),
      ),
    ),
  );
}

const panel = ReevStatusPanel(running: true, goalObjective: 'Ship');

Finder capsule() => find.byKey(const Key('status-capsule'));
Finder card() => find.byKey(const Key('status-collapse'));

/// The card's working indicator animates for as long as the session runs, so
/// `pumpAndSettle` never returns once the panel is expanded. Pump fixed frames
/// instead, and never read a measurement before the frame has settled.
Future<void> settle(WidgetTester t) async {
  await t.pump();
  await t.pump(const Duration(milliseconds: 400));
}

Future<void> openMenu(WidgetTester t) async {
  await t.tap(find.byKey(const Key('status-display-menu')));
  await settle(t);
}

void main() {
  testWidgets('auto opens as the capsule', (t) async {
    await t.pumpWidget(app(panel));
    expect(capsule(), findsOneWidget);
    expect(card(), findsNothing);
  });

  testWidgets('expanded opens as the card', (t) async {
    final c = ReevStatusDisplayModeController(ReevStatusDisplayMode.expanded);
    await t.pumpWidget(app(panel, c: c));
    expect(card(), findsOneWidget);
    expect(capsule(), findsNothing);
  });

  testWidgets('collapsed opens as the capsule', (t) async {
    final c = ReevStatusDisplayModeController(ReevStatusDisplayMode.collapsed);
    await t.pumpWidget(app(panel, c: c));
    expect(capsule(), findsOneWidget);
    expect(card(), findsNothing);
  });

  testWidgets('collapsed is not a lock: the capsule still expands', (t) async {
    final c = ReevStatusDisplayModeController(ReevStatusDisplayMode.collapsed);
    await t.pumpWidget(app(panel, c: c));
    await t.tap(capsule());
    await settle(t);
    expect(card(), findsOneWidget);
  });

  testWidgets('expanded: the collapse control still returns the capsule',
      (t) async {
    final c = ReevStatusDisplayModeController(ReevStatusDisplayMode.expanded);
    await t.pumpWidget(app(panel, c: c));
    await t.tap(card());
    await settle(t);
    expect(capsule(), findsOneWidget);
  });

  testWidgets('a mode change drops the local toggle', (t) async {
    final c = ReevStatusDisplayModeController(ReevStatusDisplayMode.expanded);
    await t.pumpWidget(app(panel, c: c));
    await t.tap(card());
    await settle(t);
    expect(capsule(), findsOneWidget);

    c.mode = ReevStatusDisplayMode.collapsed;
    await settle(t);
    expect(capsule(), findsOneWidget);

    // The reader collapsed by hand under `expanded`; switching away and back
    // must not resurrect that tap, or the mode would stop meaning anything.
    c.mode = ReevStatusDisplayMode.expanded;
    await settle(t);
    expect(card(), findsOneWidget);
  });

  testWidgets('no scope: auto, and the menu still switches mode', (t) async {
    await t.pumpWidget(app(panel));
    expect(capsule(), findsOneWidget);
    // The menu lives in the expanded card, as in the reference: the capsule has
    // no display-mode entry point of its own, so expand first.
    await t.tap(capsule());
    await settle(t);
    await openMenu(t);
    await t.tap(find.byKey(const Key('status-display-mode-expanded')));
    await settle(t);
    expect(card(), findsOneWidget);
  });

  testWidgets('the menu checks the mode the scope holds', (t) async {
    final c = ReevStatusDisplayModeController(ReevStatusDisplayMode.collapsed);
    await t.pumpWidget(app(panel, c: c));
    await t.tap(capsule());
    await settle(t);
    await openMenu(t);
    // The key sits on the item's label, so read the item that owns it.
    CheckedPopupMenuItem<ReevStatusDisplayMode> item(String key) =>
        t.widget<CheckedPopupMenuItem<ReevStatusDisplayMode>>(find.ancestor(
          of: find.byKey(Key(key)),
          matching: find.byType(CheckedPopupMenuItem<ReevStatusDisplayMode>),
        ));
    expect(item('status-display-mode-collapsed').checked, isTrue);
    expect(item('status-display-mode-auto').checked, isFalse);
    expect(item('status-display-mode-expanded').checked, isFalse);
  });

  testWidgets('picking a mode writes to the scope', (t) async {
    final c = ReevStatusDisplayModeController();
    await t.pumpWidget(app(panel, c: c));
    await t.tap(capsule());
    await settle(t);
    await openMenu(t);
    await t.tap(find.byKey(const Key('status-display-mode-expanded')));
    await settle(t);
    expect(c.mode, ReevStatusDisplayMode.expanded);
  });

  testWidgets('the controller notifies only on a real change', (t) async {
    final c = ReevStatusDisplayModeController();
    var calls = 0;
    c.addListener(() => calls++);
    c.mode = ReevStatusDisplayMode.auto;
    c.mode = ReevStatusDisplayMode.expanded;
    c.mode = ReevStatusDisplayMode.expanded;
    expect(calls, 1);
  });

  for (final rtl in [false, true]) {
    testWidgets('capsule frame at 360x640 ${rtl ? 'rtl' : 'ltr'}', (t) async {
      t.view.physicalSize = const Size(360, 640);
      t.view.devicePixelRatio = 1;
      addTearDown(t.view.reset);
      final c = ReevStatusDisplayModeController(ReevStatusDisplayMode.collapsed);
      await t.pumpWidget(app(panel, rtl: rtl, c: c));
      await t.pumpAndSettle();
      final box = t.renderObject<RenderBox>(capsule());
      expect(box.size.height, greaterThan(0),
          reason: 'an unpainted capsule certifies nothing');
      await expectLater(
        capsule(),
        matchesGoldenFile(
            'goldens/status_display_capsule_360x640_${rtl ? 'rtl' : 'ltr'}.png'),
      );
    });
  }
}
