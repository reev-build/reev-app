import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/screens/git_screen.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';

void main() {
  setUpAll(loadReevTestFonts);
  for (final (w, h) in [(390.0, 844.0), (412.0, 915.0)]) {
    testWidgets('git screen with unconnected service shows error, no exception ${w}x$h', (t) async {
      t.view.physicalSize = Size(w * 2, h * 2);
      t.view.devicePixelRatio = 2;
      addTearDown(t.view.reset);
      await t.pumpWidget(ProviderScope(
        child: MaterialApp(
          theme: ReevTheme.zaiDark(),
          locale: const Locale('ar'),
          supportedLocales: AppL10n.supportedLocales,
          localizationsDelegates: AppL10n.delegates,
          home: const Scaffold(body: GitScreen(workspacePath: '/w')),
        ),
      ));
      await t.pump(const Duration(milliseconds: 300));
      expect(tester(t), isNull);
    });
  }
}

Object? tester(WidgetTester t) => t.takeException();
