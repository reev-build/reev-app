import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/src/model/state.dart';
import 'package:reev_session_pane/src/widgets/access_mode_menu.dart';

/// Whole-screen golden for the access-mode card, 360x800 logical at dpr
/// 1.0625 to match the 382x850 reference recording. The scene places the
/// card at the measured position (left 64.1pt, top 385.6pt) over a manual
/// 55% scrim and a placeholder conversation backdrop; the backdrop is an
/// approximation, the card and scrim are the measured evidence.
void main() {
  Future<void> shot(WidgetTester t, ApprovalMode current, String name) async {
    const sz = Size(360, 800);
    t.view.physicalSize = Size(sz.width * 1.0625, sz.height * 1.0625);
    t.view.devicePixelRatio = 1.0625;
    addTearDown(t.view.reset);
    await t.pumpWidget(RepaintBoundary(
      key: const Key('shot'),
      child: MaterialApp(
        debugShowCheckedModeBanner: false,
        locale: const Locale('en'),
        supportedLocales: const [Locale('en'), Locale('ar')],
        localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
        theme: ReevTheme.zaiDark(),
        home: MediaQuery(
          data: const MediaQueryData(size: sz),
          child: Scaffold(
            backgroundColor: const Color(0xFF000000),
            body: Stack(children: [
              // Placeholder conversation backdrop (approximation).
              Positioned.fill(
                child: Padding(
                  padding: const EdgeInsets.fromLTRB(11, 110, 11, 0),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      for (final w in [250.0, 300.0, 210.0, 320.0, 180.0])
                        Padding(
                          padding: const EdgeInsets.only(bottom: 28),
                          child: Container(
                              height: 13,
                              width: w,
                              decoration: BoxDecoration(
                                  color: const Color(0xFF9A9A9A),
                                  borderRadius: BorderRadius.circular(3))),
                        ),
                    ],
                  ),
                ),
              ),
              // Measured scrim: rgba(0,0,0,0.55).
              const Positioned.fill(
                  child: ColoredBox(color: Color(0x8C000000))),
              // Measured card position (video px 68/409 x 360/382).
              const Positioned(
                left: 64.1,
                top: 385.6,
                child: SizedBox(
                  width: AccessModeDropdown.cardWidth,
                  child: AccessModeCard(current: ApprovalMode.twop),
                ),
              ),
            ]),
          ),
        ),
      ),
    ));
    await t.pump();
    await t.pump(const Duration(milliseconds: 300));
    await expectLater(find.byKey(const Key('shot')),
        matchesGoldenFile('goldens/${name}_360x800.png'));
  }

  testWidgets('access mode card dark (twop selected)',
      (t) => shot(t, ApprovalMode.twop, 'access_mode_card_dark'));

  testWidgets('opens over scrim, selects by mode key, barrier dismisses',
      (t) async {
    const sz = Size(360, 800);
    t.view.physicalSize = sz;
    t.view.devicePixelRatio = 1.0;
    addTearDown(t.view.reset);
    ApprovalMode? picked;
    await t.pumpWidget(MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ReevTheme.zaiDark(),
      home: MediaQuery(
        data: const MediaQueryData(size: sz),
        child: Scaffold(
          body: Align(
            alignment: Alignment.bottomLeft,
            child: Padding(
              padding: const EdgeInsets.only(left: 64.1, bottom: 36.7),
              child: AccessModeDropdown(
                key: const Key('mode-chip'),
                current: ApprovalMode.normal,
                onSelected: (m) => picked = m,
                child: const AccessModeTrigger(),
              ),
            ),
          ),
        ),
      ),
    ));
    await t.tap(find.byKey(const Key('mode-chip')));
    await t.pumpAndSettle();
    // Row order from the reference recording, keyed by ApprovalMode.
    final ys = [
      for (final m in AccessModeDropdown.displayOrder)
        t.getTopLeft(find.byKey(Key('access-option-${m.name}'))).dy,
    ];
    final sorted = List<double>.of(ys)..sort();
    expect(ys, sorted);
    expect(AccessModeDropdown.displayOrder.last, ApprovalMode.twop);
    // Scrim present.
    expect(
        find.byWidgetPredicate((w) =>
            w is ModalBarrier &&
            w.color == const Color(0x8C000000) &&
            w.dismissible),
        findsOneWidget);
    // Select Full access: it is confirmed before it takes effect (row 94).
    await t.tap(find.byKey(const Key('access-option-yolo')));
    await t.pumpAndSettle();
    expect(picked, isNull, reason: 'picking Full access only opens the confirm');
    expect(find.byKey(const Key('yolo-confirm-cta')), findsOneWidget);
    await t.tap(find.byKey(const Key('yolo-confirm-ack')));
    await t.pumpAndSettle();
    await t.tap(find.byKey(const Key('yolo-confirm-cta')));
    await t.pumpAndSettle();
    expect(picked, ApprovalMode.yolo,
        reason: 'accepting the confirmation switches the mode');
    expect(find.byKey(const Key('access-option-yolo')), findsNothing);
    // Reopen and dismiss via barrier.
    await t.tap(find.byKey(const Key('mode-chip')));
    await t.pumpAndSettle();
    expect(find.byKey(const Key('access-option-plan')), findsOneWidget);
    await t.tapAt(const Offset(180, 100));
    await t.pumpAndSettle();
    expect(find.byKey(const Key('access-option-plan')), findsNothing);
  });
}
