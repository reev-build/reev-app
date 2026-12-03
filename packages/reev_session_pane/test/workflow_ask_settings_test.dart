import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:material_ui/material_ui.dart' show GlobalMaterialLocalizations;
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/src/logic/thought_levels.dart';
import 'package:reev_session_pane/src/logic/workflow_ask_settings.dart';
import 'package:reev_session_pane/src/logic/workflow_input.dart';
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

/// A no-catalog choices surface (the only kind the pane builds).
WorkflowSettingsModelChoices<ThoughtLevelOption> choicesFor(BuildContext context) {
  final s = PaneStrings.of(context);
  return WorkflowSettingsModelChoices<ThoughtLevelOption>(
    formatMessage: (id, [values]) => values == null
        ? s.t(paneMessageKey(id))
        : s.tf(
            paneMessageKey(id), values.map((k, v) => MapEntry(k, '$v'))),
    catalog: const WorkflowSettingsModelCatalog<ThoughtLevelOption>(ready: true),
    sessionModel: null,
  );
}

void main() {
  group('WorkflowAskWasTail', () {
    testWidgets('was text + reset; disabled swallows the tap', (t) async {
      var resets = 0;
      await t.pumpWidget(wrap(Row(children: [
        WorkflowAskWasTail(
            disabled: false,
            onReset: () => resets++,
            testId: 'x',
            value: 'gpt-5'),
      ])));
      await t.pump();
      expect(find.text('· was gpt-5'), findsOneWidget);
      await t.tap(find.byKey(const Key('x-reset')));
      expect(resets, 1);

      await t.pumpWidget(wrap(Row(children: [
        WorkflowAskWasTail(
            disabled: true, onReset: () => resets++, testId: 'x', value: 'v'),
      ])));
      await t.pump();
      await t.tap(find.byKey(const Key('x-reset')), warnIfMissed: false);
      expect(resets, 1);
    });
  });

  group('WorkflowAskBoundLine', () {
    Widget line({
      int? bound,
      bool changed = false,
      int? defaultConcurrency,
      bool disabled = false,
      int? initial,
      ValueChanged<int>? onChange,
      VoidCallback? onReset,
    }) =>
        WorkflowAskBoundLine(
          bound: bound,
          changed: changed,
          defaultConcurrency: defaultConcurrency,
          disabled: disabled,
          initial: initial,
          onChange: onChange ?? (_) {},
          onReset: onReset ?? () {},
        );

    testWidgets('tail: = default / default N / none-of-its-own / none',
        (t) async {
      await t.pumpWidget(wrap(line(bound: 13, defaultConcurrency: 13)));
      await t.pump();
      expect(find.text('· = default'), findsOneWidget);

      await t.pumpWidget(wrap(line(bound: 4, defaultConcurrency: 13)));
      await t.pump();
      expect(find.text('· default 13'), findsOneWidget);

      await t.pumpWidget(wrap(line(bound: null)));
      await t.pump();
      expect(find.text('· no limit of its own'), findsOneWidget);

      await t.pumpWidget(wrap(line(bound: 7)));
      await t.pump();
      expect(find.byKey(const Key('workflow-permission-settings-bound-tail')),
          findsNothing);
    });

    testWidgets('stepper clamps and disables at the edges', (t) async {
      final seen = <int>[];
      await t.pumpWidget(wrap(line(bound: 1, onChange: seen.add)));
      await t.pump();
      // minus disabled at 1
      await t.tap(find.byKey(const Key('workflow-permission-settings-bound-decrease')),
          warnIfMissed: false);
      expect(seen, isEmpty);
      await t.tap(find.byKey(const Key('workflow-permission-settings-bound-increase')));
      expect(seen, [2]);

      // typing 0 clamps to 1
      await t.enterText(
          find.byKey(const Key('workflow-permission-settings-bound-value')), '0');
      expect(seen, [2, 1]);
      // junk is ignored
      await t.enterText(
          find.byKey(const Key('workflow-permission-settings-bound-value')), 'x');
      expect(seen, [2, 1]);
    });

    testWidgets('plus disabled with no bound; typing sets one', (t) async {
      final seen = <int>[];
      await t.pumpWidget(wrap(line(bound: null, onChange: seen.add)));
      await t.pump();
      await t.tap(find.byKey(const Key('workflow-permission-settings-bound-increase')),
          warnIfMissed: false);
      expect(seen, isEmpty);
      await t.enterText(
          find.byKey(const Key('workflow-permission-settings-bound-value')), '9');
      expect(seen, [9]);
    });

    testWidgets('changed line grows the was tail; reset fires', (t) async {
      var resets = 0;
      await t.pumpWidget(wrap(line(
          bound: 4,
          changed: true,
          initial: 13,
          defaultConcurrency: 13,
          onReset: () => resets++)));
      await t.pump();
      expect(find.text('· was 13'), findsOneWidget);
      await t.tap(find.byKey(const Key('workflow-permission-settings-bound-reset')));
      expect(resets, 1);

      await t.pumpWidget(wrap(line(
          bound: null,
          changed: true,
          initial: null,
          onReset: () => resets++)));
      await t.pump();
      expect(find.text('· was no limit of its own'), findsOneWidget);
    });
  });

  group('WorkflowAskPlainSettings', () {
    testWidgets('absent entirely when neither field is set', (t) async {
      await t.pumpWidget(wrap(const WorkflowAskPlainSettings()));
      await t.pump();
      expect(find.byKey(const Key('workflow-permission-subagent-model')),
          findsNothing);
      expect(find.byKey(const Key('workflow-permission-max-concurrency')),
          findsNothing);
    });

    testWidgets('model above, bound below; plural forms', (t) async {
      await t.pumpWidget(wrap(const WorkflowAskPlainSettings(
        maxConcurrency: 1,
        subagentModel: (text: 'gpt-5', tooltip: 'canonical'),
      )));
      await t.pump();
      expect(find.text('Subagents run on gpt-5'), findsOneWidget);
      expect(find.text('At most 1 subagent at once'), findsOneWidget);

      await t.pumpWidget(wrap(const WorkflowAskPlainSettings(
        maxConcurrency: 4,
        scriptNamesModels: true,
        subagentModel: (text: 'gpt-5', tooltip: 'canonical'),
      )));
      await t.pump();
      expect(find.text('By default, subagents run on gpt-5'), findsOneWidget);
      expect(find.text('At most 4 subagents at once'), findsOneWidget);
    });

    testWidgets('Arabic plural ladder (zero/two forms)', (t) async {
      await t.pumpWidget(wrap(const WorkflowAskPlainSettings(maxConcurrency: 2),
          locale: const Locale('ar')));
      await t.pump();
      expect(find.text('وكيلين فرعيين كحد أقصى في الوقت نفسه'), findsOneWidget);
    });
  });

  group('WorkflowAskSettings', () {
    testWidgets('session model: no-catalog sentence + reason tail', (t) async {
      await t.pumpWidget(wrap(Builder(
        builder: (context) => WorkflowAskSettings(
          adjustable: const WorkflowAdjustableSettings(
              subagentModel: true, defaultConcurrency: 13),
          disabled: false,
          input: const <String, Object?>{},
          choices: choicesFor(context),
          scriptNamesModels: false,
        ),
      )));
      await t.pump();
      expect(find.text('Subagents stay on the session model'), findsOneWidget);
      expect(find.text('· this agent has no model catalog'), findsOneWidget);
    });

    testWidgets('concrete model: lead + resolved name with tooltip',
        (t) async {
      await t.pumpWidget(wrap(Builder(
        builder: (context) => WorkflowAskSettings(
          adjustable: const WorkflowAdjustableSettings(
              subagentModel: true, defaultConcurrency: 13),
          disabled: false,
          input: const {'subagent_model': 'openai/gpt-5'},
          choices: choicesFor(context),
          scriptNamesModels: true,
        ),
      )));
      await t.pump();
      expect(find.textContaining('By default, subagents run on'),
          findsOneWidget);
    });

    testWidgets('bound draft: change reports content, reset reports null',
        (t) async {
      final contents = <WorkflowAskSettingsContent?>[];
      await t.pumpWidget(wrap(Builder(
        builder: (context) => WorkflowAskSettings(
          adjustable: const WorkflowAdjustableSettings(
              subagentModel: false, defaultConcurrency: 13),
          disabled: false,
          input: const {'max_concurrency': 13},
          choices: choicesFor(context),
          scriptNamesModels: false,
          onContentChange: contents.add,
        ),
      )));
      await t.pump();
      // starts at the default: no was tail
      expect(find.text('· = default'), findsOneWidget);

      await t.tap(find.byKey(const Key('workflow-permission-settings-bound-decrease')));
      await t.pump();
      expect(contents.last, isNotNull);
      expect(contents.last!.hasMaxConcurrency, isTrue);
      expect(contents.last!.maxConcurrency, 12);
      expect(find.text('· was 13'), findsOneWidget);

      await t.tap(find.byKey(const Key('workflow-permission-settings-bound-reset')));
      await t.pump();
      expect(contents.last, isNull);
      expect(find.text('· was 13'), findsNothing);
    });

    testWidgets('Arabic: no-catalog sentence resolves from the ar map',
        (t) async {
      await t.pumpWidget(wrap(
          Builder(
            builder: (context) => WorkflowAskSettings(
              adjustable: const WorkflowAdjustableSettings(
                  subagentModel: true, defaultConcurrency: 13),
              disabled: false,
              input: const <String, Object?>{},
              choices: choicesFor(context),
              scriptNamesModels: false,
            ),
          ),
          locale: const Locale('ar')));
      await t.pump();
      expect(find.text('يبقى الوكلاء الفرعيون على نموذج الجلسة'), findsOneWidget);
      expect(find.text('· ليس لهذا الوكيل فهرس نماذج'), findsOneWidget);
    });
  });
}
