import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:material_ui/material_ui.dart' show GlobalMaterialLocalizations;
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/src/logic/thought_levels.dart';
import 'package:reev_session_pane/src/logic/workflow_input.dart';
import 'package:reev_session_pane/src/logic/workflow_ask_settings.dart';
import 'package:reev_session_pane/src/logic/workflow_settings_model_choices.dart';
import 'package:reev_session_pane/src/l10n/strings.dart';
import 'package:reev_session_pane/src/widgets/workflow_timeline/ask_settings.dart';

Widget wrap(Widget child,
    {Size size = const Size(390, 300), Locale locale = const Locale('en')}) {
  return MaterialApp(
    debugShowCheckedModeBanner: false,
    locale: locale,
    supportedLocales: const [Locale('en'), Locale('ar')],
    localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
    theme: ReevTheme.zaiDark(),
    home: MediaQuery(
      data: MediaQueryData(size: size),
      child: Scaffold(
        body: SizedBox(width: size.width, child: child),
      ),
    ),
  );
}

const providers = [(providerId: 'acme', providerName: 'Acme')];
const models = [
  WorkflowCatalogModel(providerId: 'acme', modelId: 'gpt-x', thoughtValues: ['low', 'high']),
  WorkflowCatalogModel(providerId: 'acme', modelId: 'gpt-y', thoughtValues: ['low', 'high']),
  WorkflowCatalogModel(providerId: 'acme', modelId: 'gpt-z', thoughtValues: ['max']),
];

/// A choices surface over a served catalog (the host-built kind).
WorkflowSettingsModelChoices<ThoughtLevelOption> choicesFor(
  BuildContext context, {
  ({String providerId, String modelId})? sessionModel =
      (providerId: 'acme', modelId: 'gpt-x'),
}) {
  final s = PaneStrings.of(context);
  String format(String id, [Map<String, Object>? values]) => values == null
      ? s.t(paneMessageKey(id))
      : s.tf(paneMessageKey(id), values.map((k, v) => MapEntry(k, '$v')));
  return WorkflowSettingsModelChoices<ThoughtLevelOption>(
    formatMessage: format,
    catalog: buildWorkflowSettingsModelCatalog(
      providers: providers,
      models: models,
      format: format,
    ),
    sessionModel: sessionModel,
  );
}

Map<String, Object> inputFor(String? subagentModel, {int? maxConcurrency}) => {
      if (subagentModel != null) 'subagent_model': subagentModel,
      if (maxConcurrency != null) 'max_concurrency': maxConcurrency,
      'adjustable_settings': {'subagent_model': true, 'concurrency_ceiling': 13},
    };

void main() {
  group('buildWorkflowSettingsModelCatalog', () {
    test('groups use the custom: codec; default level is the LAST value', () {
      final catalog = buildWorkflowSettingsModelCatalog(
        providers: providers,
        models: models,
        format: (id) => id,
      );
      expect(catalog.groups.length, 1);
      expect(catalog.groups.single.label, 'Acme');
      expect(
        catalog.groups.single.items.map((i) => i.value),
        ['custom:acme:gpt-x', 'custom:acme:gpt-y', 'custom:acme:gpt-z'],
      );
      expect(catalog.defaultThoughtLevelFor?.call('acme', 'gpt-x'), 'high');
      final option = catalog.thoughtOptionFor
          ?.call(providerId: 'acme', modelId: 'gpt-x', currentLevel: 'low');
      expect(option?.currentValue, 'low');
      expect(option?.entries.map((e) => e.value), ['low', 'high']);
      // A level the model no longer offers is not a current value.
      final stale = catalog.thoughtOptionFor
          ?.call(providerId: 'acme', modelId: 'gpt-x', currentLevel: 'turbo');
      expect(stale?.currentValue, '');
    });
  });

  group('WorkflowAskSettings selectable branch', () {
    testWidgets('model chip + thought placeholder + stepper render', (t) async {
      await t.pumpWidget(wrap(Builder(
        builder: (context) => WorkflowAskSettings(
          adjustable: const WorkflowAdjustableSettings(
              subagentModel: true, defaultConcurrency: 13),
          disabled: false,
          input: inputFor('acme/gpt-x'),
          choices: choicesFor(context),
          scriptNamesModels: false,
          hasSessionModel: true,
          onContentChange: (_) {},
        ),
      )));
      await t.pump();
      expect(find.byKey(const Key('workflow-permission-settings-model-trigger')),
          findsOneWidget);
      expect(find.text('Acme/gpt-x'), findsWidgets);
      expect(find.byKey(const Key('workflow-permission-settings-thought-trigger')),
          findsOneWidget);
      expect(find.text('Select reasoning level'), findsOneWidget);
      expect(find.byKey(const Key('workflow-permission-settings-bound-value')),
          findsOneWidget);
    });

    testWidgets('picking a model sends its canonical with the default level',
        (t) async {
      final contents = <WorkflowAskSettingsContent?>[];
      await t.pumpWidget(wrap(Builder(
        builder: (context) => WorkflowAskSettings(
          adjustable: const WorkflowAdjustableSettings(
              subagentModel: true, defaultConcurrency: 13),
          disabled: false,
          input: inputFor('acme/gpt-x'),
          choices: choicesFor(context),
          scriptNamesModels: false,
          hasSessionModel: true,
          onContentChange: contents.add,
        ),
      )));
      await t.pump();
      await t.tap(find.byKey(const Key('workflow-permission-settings-model-trigger')));
      await t.pumpAndSettle();
      // Session model first, then the provider group.
      expect(find.byKey(const Key('workflow-ask-model-item:workflow-settings:session-model')),
          findsOneWidget);
      expect(find.text('Acme'), findsOneWidget);
      await t.tap(find.byKey(const Key('workflow-ask-model-item:custom:acme:gpt-y')));
      await t.pumpAndSettle();
      expect(contents, hasLength(1));
      expect(contents.single!.hasSubagentModel, isTrue);
      expect(contents.single!.subagentModel, 'acme/gpt-y\$high');
      expect(contents.single!.hasMaxConcurrency, isFalse);
      // The thought chip follows the new model's current level.
      expect(find.text('High'), findsOneWidget);
      // The changed line grows the "was" tail.
      expect(find.text('· was Acme/gpt-x'), findsOneWidget);
    });

    testWidgets('picking the session model sends null', (t) async {
      final contents = <WorkflowAskSettingsContent?>[];
      await t.pumpWidget(wrap(Builder(
        builder: (context) => WorkflowAskSettings(
          adjustable: const WorkflowAdjustableSettings(
              subagentModel: true, defaultConcurrency: 13),
          disabled: false,
          input: inputFor('acme/gpt-x'),
          choices: choicesFor(context),
          scriptNamesModels: false,
          hasSessionModel: true,
          onContentChange: contents.add,
        ),
      )));
      await t.pump();
      await t.tap(find.byKey(const Key('workflow-permission-settings-model-trigger')));
      await t.pumpAndSettle();
      await t.tap(find.byKey(
          const Key('workflow-ask-model-item:workflow-settings:session-model')));
      await t.pumpAndSettle();
      expect(contents.single!.hasSubagentModel, isTrue);
      expect(contents.single!.subagentModel, isNull);
      expect(find.text('session model'), findsWidgets);
    });

    testWidgets('an unavailable model blocks; picking another unblocks',
        (t) async {
      final blocked = <bool>[];
      final contents = <WorkflowAskSettingsContent?>[];
      await t.pumpWidget(wrap(Builder(
        builder: (context) => WorkflowAskSettings(
          adjustable: const WorkflowAdjustableSettings(
              subagentModel: true, defaultConcurrency: 13),
          disabled: false,
          input: inputFor('acme/gone'),
          choices: choicesFor(context),
          scriptNamesModels: false,
          hasSessionModel: true,
          onBlockedChange: blocked.add,
          onContentChange: contents.add,
        ),
      )));
      await t.pump();
      await t.pump();
      expect(blocked, [true]);
      expect(find.text('unavailable'), findsOneWidget);

      await t.tap(find.byKey(const Key('workflow-permission-settings-model-trigger')));
      await t.pumpAndSettle();
      await t.tap(find.byKey(const Key('workflow-ask-model-item:custom:acme:gpt-x')));
      await t.pumpAndSettle();
      expect(blocked, [true, false]);
      expect(contents.single!.subagentModel, 'acme/gpt-x\$high');
    });

    testWidgets('thought level pick counts as a model change', (t) async {
      final contents = <WorkflowAskSettingsContent?>[];
      await t.pumpWidget(wrap(Builder(
        builder: (context) => WorkflowAskSettings(
          adjustable: const WorkflowAdjustableSettings(
              subagentModel: true, defaultConcurrency: 13),
          disabled: false,
          input: inputFor('acme/gpt-x\$low'),
          choices: choicesFor(context),
          scriptNamesModels: false,
          hasSessionModel: true,
          onContentChange: contents.add,
        ),
      )));
      await t.pump();
      expect(find.text('Low'), findsOneWidget);
      await t.tap(find.byKey(const Key('workflow-permission-settings-thought-trigger')));
      await t.pumpAndSettle();
      await t.tap(find.byKey(const Key('workflow-ask-thought-item:high')));
      await t.pumpAndSettle();
      expect(contents.single!.hasSubagentModel, isTrue);
      expect(contents.single!.subagentModel, 'acme/gpt-x\$high');
      expect(find.text('High'), findsOneWidget);
    });

    testWidgets('a single fixed level renders no dropdown', (t) async {
      await t.pumpWidget(wrap(Builder(
        builder: (context) => WorkflowAskSettings(
          adjustable: const WorkflowAdjustableSettings(
              subagentModel: true, defaultConcurrency: 13),
          disabled: false,
          input: inputFor('acme/gpt-z\$max'),
          choices: choicesFor(context),
          scriptNamesModels: false,
          hasSessionModel: true,
          onContentChange: (_) {},
        ),
      )));
      await t.pump();
      expect(find.text('Max'), findsOneWidget);
      expect(find.byKey(const Key('workflow-permission-settings-thought-trigger')),
          findsNothing);
    });

    testWidgets('no catalog keeps the non-selectable sentence', (t) async {
      await t.pumpWidget(wrap(Builder(
        builder: (context) => WorkflowAskSettings(
          adjustable: const WorkflowAdjustableSettings(
              subagentModel: true, defaultConcurrency: 13),
          disabled: false,
          input: inputFor('acme/gpt-x'),
          choices: WorkflowSettingsModelChoices<ThoughtLevelOption>(
            formatMessage: (id, [values]) => id,
            catalog: const WorkflowSettingsModelCatalog<ThoughtLevelOption>(
                ready: true),
            sessionModel: null,
          ),
          scriptNamesModels: false,
          onContentChange: (_) {},
        ),
      )));
      await t.pump();
      expect(find.byKey(const Key('workflow-permission-settings-model-trigger')),
          findsNothing);
      expect(find.text('Subagents run on gpt-x'), findsOneWidget);
    });

    testWidgets('Arabic: chips render with localized level words', (t) async {
      await t.pumpWidget(wrap(
          Builder(
            builder: (context) => WorkflowAskSettings(
              adjustable: const WorkflowAdjustableSettings(
                  subagentModel: true, defaultConcurrency: 13),
              disabled: false,
              input: inputFor('acme/gpt-x\$low'),
              choices: choicesFor(context),
              scriptNamesModels: false,
              hasSessionModel: true,
              onContentChange: (_) {},
            ),
          ),
          locale: const Locale('ar')));
      await t.pump();
      await t.pump();
      expect(find.byKey(const Key('workflow-permission-settings-model-trigger')),
          findsOneWidget);
      expect(find.text('منخفض'), findsOneWidget);
      expect(t.takeException(), isNull);
    });
  });
}
