import 'support.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' show ListTile;
import 'package:reev_app/app.dart';
import 'package:reev_app/router.dart';
import 'package:reev_app/shell/app_state.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_settings/reev_settings.dart';

/// Emulator a11y findings (merged-38): entry tiles ~42dp, settings rows
/// ~45dp, last row clipped by the nav bar. This test pins the real rendered
/// geometry so a stale or partial merge is caught locally.
void main() {
  setUpAll(loadReevTestFonts);
  testWidgets('settings hub: 48dp rows, last row clears the nav bar',
      (t) async {
    t.view.physicalSize = const Size(390 * 3, 844 * 3);
    t.view.devicePixelRatio = 3;
    t.view.viewPadding = const FakeViewPadding(bottom: 72);
    t.view.padding = const FakeViewPadding(bottom: 72);
    addTearDown(t.view.reset);
    final c = ProviderContainer(overrides: [
      localeProvider.overrideWith((_) => const Locale('ar')),
      ...fakeTransportOverrides(),
    ]);
    addTearDown(c.dispose);
    await t.pumpWidget(UncontrolledProviderScope(
        container: c,
        child: ReevApp(router: buildRouter(initialLocation: Routes.settings))));
    await t.pump(const Duration(milliseconds: 400));

    // Entry tiles (ChatGPT, subagents).
    for (var i = 0; i < 2; i++) {
      expect(t.getSize(find.byType(ListTile).at(i)).height,
          greaterThanOrEqualTo(48),
          reason: 'entry tile $i');
    }
    // Settings hub section rows (semantics buttons inside SettingsPage).
    final page = find.byType(SettingsPage);
    final buttons = find.descendant(
        of: page,
        matching: find.byWidgetPredicate(
            (w) => w is Semantics && w.properties.button == true));
    final found = buttons.evaluate().length;
    expect(found, greaterThan(5), reason: 'hub rows rendered');
    var lastBottom = 0.0;
    for (var j = 0; j < found; j++) {
      final f = buttons.at(j);
      final s = t.getSize(f);
      expect(s.height, greaterThanOrEqualTo(48), reason: 'hub row $j');
      final bottom = t.getTopLeft(f).dy + s.height;
      if (bottom > lastBottom) lastBottom = bottom;
    }
    // Bottom inset: scroll to the very end; the final row must clear the
    // system nav bar (72px = 24dp; SafeArea consumed it, so content ends at
    // 820).
    final list = find.descendant(
        of: page, matching: find.byType(ListView)).first;
    await t.drag(list, const Offset(0, -4000));
    await t.pump(const Duration(milliseconds: 400));
    final after = find.descendant(
        of: page,
        matching: find.byWidgetPredicate(
            (w) => w is Semantics && w.properties.button == true));
    lastBottom = 0;
    for (var j = 0; j < after.evaluate().length; j++) {
      final f = after.at(j);
      final bottom = t.getTopLeft(f).dy + t.getSize(f).height;
      if (bottom > lastBottom) lastBottom = bottom;
    }
    expect(lastBottom, lessThanOrEqualTo(844 - 24),
        reason: 'last row clipped by nav bar');
  });
}
