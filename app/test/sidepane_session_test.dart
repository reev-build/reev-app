import 'support.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/app.dart';
import 'package:reev_app/shell/slots.dart';
import 'package:reev_app/router.dart';
import 'package:reev_app/shell/app_state.dart';
import 'package:reev_app/shell/side_pane_drawer.dart';
import 'package:reev_design/testing.dart';

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('session header side-pane button opens the side pane', (t) async {
    final r = buildRouter(initialLocation: Routes.session('s1'));
    final c = ProviderContainer(
        overrides: [localeProvider.overrideWith((_) => const Locale('en')), ...fakeTransportOverrides()]);
    addTearDown(c.dispose);
    await t.pumpWidget(UncontrolledProviderScope(
        container: c, child: ReevApp(router: r, slots: const ReevSlots())));
    await t.pump();
    await t.pump(const Duration(milliseconds: 400));
    final hdr = find.byKey(const Key('hdr-sidepane'));
    expect(hdr, findsOneWidget, reason: 'session pane header must show the side-pane button');
    await t.tap(hdr);
    await t.pump();
    await t.pump(const Duration(milliseconds: 400));
    expect(c.read(chromeProvider).sidePane, isTrue,
        reason: 'tap on hdr-sidepane must toggle chrome.sidePane');
    expect(find.byType(SidePaneDrawer), findsOneWidget);
  });
}
