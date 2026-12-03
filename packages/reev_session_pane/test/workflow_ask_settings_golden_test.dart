import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:material_ui/material_ui.dart' show GlobalMaterialLocalizations;
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/src/logic/thought_levels.dart';
import 'package:reev_session_pane/src/logic/workflow_input.dart';
import 'package:reev_session_pane/src/logic/workflow_settings_model_choices.dart';
import 'package:reev_session_pane/src/l10n/strings.dart';
import 'package:reev_session_pane/src/widgets/workflow_timeline/ask_settings.dart';

/// The confirmation window's settings in one static frame: the adjustable
/// pair (no-catalog model sentence + stepper at the default), the same pair
/// with a changed bound (medium value + "was" tail), and the plain-text
/// conditional lines of an old agent (model + concurrency).
class _GoldenSurface extends StatelessWidget {
  const _GoldenSurface();

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    choices() => WorkflowSettingsModelChoices<ThoughtLevelOption>(
          formatMessage: (id, [values]) => values == null
              ? s.t(paneMessageKey(id))
              : s.tf(paneMessageKey(id), values.map((k, v) => MapEntry(k, '$v'))),
          catalog: const WorkflowSettingsModelCatalog<ThoughtLevelOption>(ready: true),
          sessionModel: null,
        );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        WorkflowAskSettings(
          adjustable: const WorkflowAdjustableSettings(
              subagentModel: true, defaultConcurrency: 13),
          disabled: false,
          input: const {'max_concurrency': 13},
          choices: choices(),
          scriptNamesModels: false,
          onContentChange: (_) {},
        ),
        const SizedBox(height: 16),
        const WorkflowAskPlainSettings(
          maxConcurrency: 4,
          subagentModel: (
            text: 'gpt-5',
            tooltip: 'Subagents run on gpt-5.\nopenai/gpt-5',
          ),
        ),
      ],
    );
  }
}

void main() {
  const sizes = [Size(390, 844), Size(412, 915), Size(430, 932)];

  Future<void> shot(
      WidgetTester t, Size sz, Brightness b, bool arabic, String name) async {
    t.view.physicalSize = Size(sz.width * 2.75, sz.height * 2.75);
    t.view.devicePixelRatio = 2.75;
    addTearDown(t.view.reset);
    await t.pumpWidget(RepaintBoundary(
      key: const Key('shot'),
      child: MaterialApp(
        debugShowCheckedModeBanner: false,
        locale: arabic ? const Locale('ar') : const Locale('en'),
        supportedLocales: const [Locale('en'), Locale('ar')],
        localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
        theme: b == Brightness.dark ? ReevTheme.zaiDark() : ReevTheme.zaiLight(),
        home: MediaQuery(
          data: MediaQueryData(size: sz),
          child: const Scaffold(
            body: Padding(
              padding: EdgeInsets.all(16),
              child: _GoldenSurface(),
            ),
          ),
        ),
      ),
    ));
    await t.pump();
    // One step down from the default: the changed bound goes medium and the
    // ". was 13" tail grows its reset chip.
    await t.tap(find
        .byKey(const Key('workflow-permission-settings-bound-decrease'))
        .first);
    await t.pump();
    await expectLater(
        find.byKey(const Key('shot')),
        matchesGoldenFile(
            'goldens/${name}_${sz.width.toInt()}x${sz.height.toInt()}.png'));
  }

  for (final sz in sizes) {
    final tag = '${sz.width.toInt()}x${sz.height.toInt()}';
    testWidgets('ask settings dark $tag',
        (t) => shot(t, sz, Brightness.dark, false, 'workflow_ask_dark'));
    testWidgets('ask settings light $tag',
        (t) => shot(t, sz, Brightness.light, false, 'workflow_ask_light'));
    testWidgets('ask settings ar dark $tag',
        (t) => shot(t, sz, Brightness.dark, true, 'workflow_ask_ar_dark'));
  }
}
