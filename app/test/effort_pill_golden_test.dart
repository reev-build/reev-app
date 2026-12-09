// The composer's effort pill as it reaches the screen: one fixed image, so a
// word that regresses to a raw level id, or a font/padding change that shifts
// the row, fails here instead of shipping.
//
// The render is deliberately the production path: the app's own localization
// delegates (AppL10n.delegates carries ReevL10n.delegate), locale en, and a
// catalog shaped the way the session snapshot now delivers it - the level id in
// both value and label, as directory.rs builds {value,label} from the provider
// string.
import 'dart:io';
import 'dart:typed_data';

import 'package:flutter/foundation.dart';
import 'package:flutter/rendering.dart';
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

import 'home_shot_test.dart' show RecordingWsTransport, cmds;
import 'support.dart';

const scope = ComposerScope('mobile', 'host', null);

/// The most the effort pill may differ from its master, as a fraction of the
/// image's pixels (what GoldenFileComparator.diffPercent reports: 0.0001 is
/// 0.01%, about 40 of this image's 400000 px; the GOLDEN_DIFF line prints the
/// same number times 100).
///
/// It was 0.01 (1%) because masters were once cut on a different machine than
/// they were checked on, and that let a 0.33% redraw sit unseen. The runner
/// (dart-test 48272618033) and the sandbox now both read exactly 0 against the
/// current masters, so the slack is only a hair above zero.
const double effortPillGoldenTolerance = 0.0001;

/// A golden that tolerates a hair of differing pixels and fails on everything
/// else. A master that moves is rewritten on purpose, never silently.
class _TolerantGolden extends LocalFileComparator {
  _TolerantGolden(super.testFile);

  static const tolerance = effortPillGoldenTolerance;

  @override
  Future<bool> compare(Uint8List imageBytes, Uri golden) async {
    final result = await GoldenFileComparator.compareLists(
        imageBytes, await getGoldenBytes(golden));
    final ok = result.passed || result.diffPercent <= tolerance;
    // One line per compare, pass or fail: the gate prints nothing for a pass,
    // so a master that has drifted inside the bound is invisible. The tolerance
    // is chosen from this number, not guessed.
    // ignore: avoid_print
    print('GOLDEN_DIFF ${golden.pathSegments.last} '
        'diffPercent=${(result.diffPercent * 100).toStringAsFixed(4)}% '
        'bound=${(tolerance * 100).toStringAsFixed(2)}% '
        'passed=${result.passed} accepted=$ok');
    result.dispose();
    if (ok) return true;
    // Let the base class write the failure diff and report the percentage.
    return super.compare(imageBytes, golden);
  }
}

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('effort pill shows the level word, not the level id', (t) async {
    goldenFileComparator = _TolerantGolden(
        Uri.parse('${Directory.current.path}/test/effort_pill_golden_test.dart'));
    // A wide phone: the row has room for both the model name and the effort
    // word, which is what this image is here to pin. The narrow row (effort
    // word dropped, name kept) is covered by toolbar_fit_test.dart, where the
    // assertion is the ladder's order rather than pixels.
    t.view.physicalSize = const Size(1500, 2400);
    t.view.devicePixelRatio = 3;
    addTearDown(t.view.reset);

    final tr = RecordingWsTransport();
    final c = ProviderContainer(overrides: [
      localeProvider.overrideWith((_) => const Locale('en')),
      modelCatalogProvider.overrideWithValue(const ModelCatalog(
          [ProviderOption('deepseek', 'DeepSeek')], [
        ModelOption('deepseek', 'deepseek-v3.2', 'deepseek-v3.2',
            thoughtLevels: ['low', 'medium', 'high'],
            thoughtValues: ['low', 'medium', 'high'],
            defaultThought: 'medium')
      ])),
      activeWorkspaceIdProvider.overrideWith((_) => 'ws-1'),
      composerCommandsProvider.overrideWithValue(cmds(tr)),
      composerPortProvider.overrideWithValue(FakePort()),
      conversationTransportProvider.overrideWithValue(tr),
      activeComposerBaseProvider.overrideWith((_) => (
            workspace: const WorkspaceKey('/w'),
            scope: scope,
          )),
    ]);
    addTearDown(c.dispose);
    c.read(composerDraftProvider(scope).notifier).update((d) => d.copyWith(
        modelSelection: {
          'providerId': 'deepseek',
          'modelId': 'deepseek-v3.2',
          'thought': 1,
        }));

    await t.pumpWidget(UncontrolledProviderScope(
      container: c,
      child: MaterialApp(
        theme: ReevTheme.zaiDark(),
        locale: const Locale('en'),
        supportedLocales: const [Locale('en'), Locale('ar')],
        localizationsDelegates: const [
          ...ReevL10n.localizationsDelegates,
          ...GlobalMaterialLocalizations.delegates,
        ],
        home: Builder(builder: (context) => Scaffold(
          resizeToAvoidBottomInset: false,
          body: RepaintBoundary(
            key: const Key('shot'),
            child: MediaQuery(
              data: MediaQuery.of(context).copyWith(
                  padding: const EdgeInsets.only(top: 36),
                  viewPadding: const EdgeInsets.only(top: 36)),
              child: HomeScreen(
                composerKey: const ComposerKey(WorkspaceKey('/w'),
                    ComposerScope('mobile', 'host', null), null),
                onManageModels: () {},
                accessControl: const SizedBox(width: 48, height: 48),
                onBrowseFolder: () {},
                onOpenAutomations: () {},
                greetingClock: () => DateTime(2026, 1, 1, 11, 26),
              ),
            ),
          ),
        )),
      ),
    ));
    for (var i = 0; i < 8; i++) {
      await t.pump(const Duration(milliseconds: 100));
    }
    // The pill's word, before the pixels: this is the assertion a reader wants.
    expect(find.text('Medium'), findsWidgets);
    expect(find.text('medium'), findsNothing);
    await expectLater(
        find.byKey(const Key('shot')), matchesGoldenFile('goldens/effort_pill_en.png'));
  });
  testWidgets('effort pill shows the Arabic level word', (t) async {
    goldenFileComparator = _TolerantGolden(
        Uri.parse('${Directory.current.path}/test/effort_pill_golden_test.dart'));
    // A wide phone: the row has room for both the model name and the effort
    // word, which is what this image is here to pin. The narrow row (effort
    // word dropped, name kept) is covered by toolbar_fit_test.dart, where the
    // assertion is the ladder's order rather than pixels.
    t.view.physicalSize = const Size(1500, 2400);
    t.view.devicePixelRatio = 3;
    addTearDown(t.view.reset);

    final tr = RecordingWsTransport();
    final c = ProviderContainer(overrides: [
      localeProvider.overrideWith((_) => const Locale('ar')),
      modelCatalogProvider.overrideWithValue(const ModelCatalog(
          [ProviderOption('deepseek', 'DeepSeek')], [
        ModelOption('deepseek', 'deepseek-v3.2', 'deepseek-v3.2',
            thoughtLevels: ['low', 'medium', 'high'],
            thoughtValues: ['low', 'medium', 'high'],
            defaultThought: 'medium')
      ])),
      activeWorkspaceIdProvider.overrideWith((_) => 'ws-1'),
      composerCommandsProvider.overrideWithValue(cmds(tr)),
      composerPortProvider.overrideWithValue(FakePort()),
      conversationTransportProvider.overrideWithValue(tr),
      activeComposerBaseProvider.overrideWith((_) => (
            workspace: const WorkspaceKey('/w'),
            scope: scope,
          )),
    ]);
    addTearDown(c.dispose);
    c.read(composerDraftProvider(scope).notifier).update((d) => d.copyWith(
        modelSelection: {
          'providerId': 'deepseek',
          'modelId': 'deepseek-v3.2',
          'thought': 1,
        }));

    await t.pumpWidget(UncontrolledProviderScope(
      container: c,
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
          body: RepaintBoundary(
            key: const Key('shot'),
            child: MediaQuery(
              data: MediaQuery.of(context).copyWith(
                  padding: const EdgeInsets.only(top: 36),
                  viewPadding: const EdgeInsets.only(top: 36)),
              child: HomeScreen(
                composerKey: const ComposerKey(WorkspaceKey('/w'),
                    ComposerScope('mobile', 'host', null), null),
                onManageModels: () {},
                accessControl: const SizedBox(width: 48, height: 48),
                onBrowseFolder: () {},
                onOpenAutomations: () {},
                greetingClock: () => DateTime(2026, 1, 1, 11, 26),
              ),
            ),
          ),
        )),
      ),
    ));
    for (var i = 0; i < 8; i++) {
      await t.pump(const Duration(milliseconds: 100));
    }
    // Same assertion in Arabic: the catalog word, never the raw level id and
    // never the English word. This is the coverage the English master lacked.
    expect(find.text('متوسط'), findsWidgets);
    expect(find.text('medium'), findsNothing);
    expect(find.text('Medium'), findsNothing);
    await expectLater(
        find.byKey(const Key('shot')), matchesGoldenFile('goldens/effort_pill_ar.png'));
  });
}
