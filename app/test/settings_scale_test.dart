import 'support.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/app.dart';
import 'package:reev_app/router.dart';
import 'package:reev_app/shell/app_state.dart';
import 'package:reev_design/testing.dart';

void main() {
  setUpAll(loadReevTestFonts);
  Future<double> titleHeight(WidgetTester t, double scale) async {
    t.view.physicalSize = const Size(390 * 3, 844 * 3);
    t.view.devicePixelRatio = 3;
    t.platformDispatcher.textScaleFactorTestValue = scale;
    addTearDown(t.view.reset);
    addTearDown(t.platformDispatcher.clearAllTestValues);
    final c = ProviderContainer(overrides: [localeProvider.overrideWith((_) => const Locale('en')), ...fakeTransportOverrides()]);
    addTearDown(c.dispose);
    await t.pumpWidget(UncontrolledProviderScope(
        container: c, child: ReevApp(router: buildRouter(initialLocation: Routes.settings))));
    await t.pump(const Duration(milliseconds: 400));
    final f = find.text('Settings');
    final h = t.getSize(f.first).height;
    // Unmount and pump once so the autoDispose usage provider's zero-delay
    // dispose task runs inside the test, not after the tree is torn down.
    await t.pumpWidget(const SizedBox.shrink());
    await t.pump();
    return h;
  }

  testWidgets('settings follows the system text scale', (t) async {
    final a = await titleHeight(t, 1.0);
    final b = await titleHeight(t, 2.0);
    expect(b, greaterThan(a * 1.5), reason: '1.0 -> $a, 2.0 -> $b');
  });
}
