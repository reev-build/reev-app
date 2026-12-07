import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/screens/active_composer_base.dart'
    show activeComposerBaseProvider;
import 'package:reev_app/screens/home_screen.dart';
import 'package:reev_app/shell/app_state.dart';
import 'package:reev_app/shell/mobile_header.dart';
import 'package:reev_app/shell/services.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_state/reev_state.dart';
import 'package:reev_test_support/testing.dart';

import 'home_shot_test.dart' show RecordingWsTransport, cmds;
import 'support.dart';

// The home surface in the Arabic build: the greeting, the composer's hint, the
// model chip. A golden cannot tell an English string from an Arabic one; this
// reads the strings the frame draws and refuses our prose in Latin letters.
void main() {
  setUpAll(loadReevTestFonts);
  testWidgets('home in Arabic draws no English prose', (t) async {
    t.view.physicalSize = const Size(390, 844);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    final tr = RecordingWsTransport();
    await t.pumpWidget(ProviderScope(
      overrides: [
        localeProvider.overrideWith((_) => const Locale('ar')),
        modelCatalogProvider.overrideWithValue(const ModelCatalog(
            [ProviderOption('deepseek', 'DeepSeek')], [
          ModelOption('deepseek', 'deepseek-v3.2', 'deepseek-v3.2',
              thoughtLevels: ['Off', 'On'],
              thoughtValues: ['off', 'on'],
              defaultThought: 'on')
        ])),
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
        locale: const Locale('ar'),
        supportedLocales: const [Locale('en'), Locale('ar')],
        localizationsDelegates: const [
          ...ReevL10n.localizationsDelegates,
          ...GlobalMaterialLocalizations.delegates,
        ],
        home: Builder(builder: (context) => Scaffold(
              resizeToAvoidBottomInset: false,
              body: MediaQuery(
                data: MediaQuery.of(context)
                    .copyWith(padding: const EdgeInsets.only(top: 36)),
                child: Stack(children: [
                  Positioned.fill(
                      child: HomeScreen(
                    composerKey: const ComposerKey(WorkspaceKey('/w'),
                        ComposerScope('mobile', 'host', null), null),
                    onManageModels: () {},
                    accessControl: const SizedBox(width: 48, height: 48),
                    onBrowseFolder: () {},
                    onOpenAutomations: () {},
                    greetingClock: () => DateTime(2026, 1, 1, 11, 26),
                  )),
                  MobileHeaderControls(
                    sidebarOpen: false,
                    sidePaneOpen: false,
                    onToggleSidebar: () {},
                    onNewTask: () {},
                    onToggleSidePane: () {},
                    onToggleTerminal: () {},
                  ),
                ]),
              ),
            )),
      ),
    ));
    for (var i = 0; i < 6; i++) {
      await t.pump(const Duration(milliseconds: 100));
    }
    expectNoLatinProse(
      t,
      subject: find.byType(HomeScreen),
      // The fixture's own data: a provider and model name, and the file format
      // the composer offers. None of it is ours to translate.
      allow: const {'Reev', 'deepseek', 'PPT'},
      reason: 'the home screen in Arabic',
    );
  });
}
