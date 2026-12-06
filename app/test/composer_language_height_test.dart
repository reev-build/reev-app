import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/screens/active_composer_base.dart'
    show activeComposerBaseProvider;
import 'package:reev_app/screens/home_screen.dart';
import 'package:reev_app/shell/app_state.dart';
import 'package:reev_app/shell/services.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_state/reev_state.dart';

import 'home_layout_test.dart' show RecordingWsTransport, cmds;
import 'support.dart';

void main() {
  setUpAll(loadReevTestFonts);
  final heights = <String, double>{};
  for (final loc in ['en', 'ar']) {
    testWidgets('composer card height $loc', (t) async {
      t.view.physicalSize = const Size(390, 844);
      t.view.devicePixelRatio = 1;
      addTearDown(t.view.reset);
      final tr = RecordingWsTransport();
      await t.pumpWidget(ProviderScope(
        overrides: [
          localeProvider.overrideWith((_) => Locale(loc)),
          activeWorkspaceIdProvider.overrideWith((_) => 'ws-1'),
          composerCommandsProvider.overrideWithValue(cmds(tr)),
          composerPortProvider.overrideWithValue(FakePort()),
          conversationTransportProvider.overrideWithValue(tr),
          activeComposerBaseProvider.overrideWith((_) => (
                workspace: const WorkspaceKey('/w'),
                scope: const ComposerScope('mobile', 'host', null),
              )),
        ],
        child: MaterialApp(
          theme: ReevTheme.zaiDark(),
          locale: Locale(loc),
          supportedLocales: const [Locale('en'), Locale('ar')],
          localizationsDelegates: const [
            ...ReevL10n.localizationsDelegates,
            ...GlobalMaterialLocalizations.delegates,
          ],
          home: Scaffold(
            body: HomeScreen(
              composerKey: const ComposerKey(
                  WorkspaceKey('/w'), ComposerScope('mobile', 'host', null), null),
              onManageModels: () {},
              onOpenAutomations: () {},
              greetingClock: () => DateTime(2026, 1, 1, 15),
            ),
          ),
        ),
      ));
      for (var i = 0; i < 6; i++) {
        await t.pump(const Duration(milliseconds: 100));
      }
      final composer = t.getRect(find.byType(ReevComposerView));
      final editable = t.getRect(find.byType(EditableText));
      heights[loc] = composer.height;
      expect(editable.height, greaterThan(0));
      if (heights.length == 2) {
        expect(heights['ar'], closeTo(heights['en']!, 0.5),
            reason: 'the composer card is a different height in Arabic');
      }
    });
  }
}
