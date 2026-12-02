// Run save slots: chip, Save / Run again, save sheet. en + ar, phone sizes.
import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

class FakeController extends ChangeNotifier implements WorkflowRunSaveController {
  FakeController({this.entry, this.scopeLocked = false, this.directSaveUnsupported = false});
  @override
  SavedWorkflowEntry? entry;
  @override
  final bool scopeLocked;
  @override
  final bool directSaveUnsupported;
  @override
  WorkflowRunSavedState? get saved => null;
  @override
  Map<String, Object?>? get runArgs => {'a': 1};
  @override
  bool saving = false;
  @override
  bool launching = false;
  @override
  SavedWorkflowLaunchError? get launchError => null;
  @override
  void clearLaunchError() {}
  final saves = <WorkflowRunSaveSubmit>[];
  final launches = <Map<String, Object?>>[];
  final taken = <String>{};
  WorkflowsSaveResult next = const WorkflowsSaveResult.ok(
      name: 'my-flow', scope: SavedWorkflowScope.project);
  @override
  Future<WorkflowsSaveResult> save(WorkflowRunSaveSubmit input) async {
    saves.add(input);
    return next;
  }

  @override
  Future<bool> checkNameTaken(String name, SavedWorkflowScope scope) async =>
      taken.contains('${scope.name}:$name');
  @override
  Future<SavedWorkflowLaunchError?> launch(
      SavedWorkflowEntry entry, Map<String, Object?> args) async {
    launches.add(args);
    return null;
  }
}

class FakeHub implements SavedWorkflowHub {
  final opened = <String>[];
  @override
  void openWorkflow({required String name, required SavedWorkflowScope scope}) =>
      opened.add('${scope.name}:$name');
  @override
  void navigateToRun(String sessionId) {}
}

Widget _app(Widget home, {bool rtl = false}) => MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ReevTheme.zaiLight(),
      locale: Locale(rtl ? 'ar' : 'en'),
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      home: Scaffold(body: home),
    );

Widget _slots(FakeController c,
        {bool canSave = true, FakeHub? hub, bool lead = true, String? runName = 'my-flow'}) =>
    Padding(
      padding: const EdgeInsets.all(12),
      child: WorkflowRunSaveSlots(
        controller: c,
        runId: 'run-1',
        runName: runName,
        canSave: canSave,
        hub: hub,
        sendLead: lead ? (_) async {} : null,
        builder: (context, leading, trailing) => Row(children: [
          if (leading != null) leading,
          const Spacer(),
          if (trailing != null) trailing,
        ]),
      ),
    );

void main() {
  testWidgets('no saved entry: Save button, no chip; gate closed: nothing', (t) async {
    final c = FakeController();
    await t.pumpWidget(_app(_slots(c)));
    expect(find.byKey(const Key('workflow-save-open')), findsOneWidget);
    expect(find.byKey(const Key('workflow-saved-chip')), findsNothing);
    await t.pumpWidget(_app(_slots(c, canSave: false)));
    expect(find.byKey(const Key('workflow-save-open')), findsNothing);
  });

  testWidgets('saved entry: chip is a fact (shown even when canSave is false), Run again', (t) async {
    final c = FakeController(
        entry: const SavedWorkflowEntry(name: 'my-flow', scope: SavedWorkflowScope.project));
    final hub = FakeHub();
    await t.pumpWidget(_app(_slots(c, canSave: false, hub: hub)));
    expect(find.byKey(const Key('workflow-saved-chip')), findsOneWidget);
    expect(find.byKey(const Key('workflow-save-run-again')), findsNothing);
    await t.tap(find.byKey(const Key('workflow-saved-chip')));
    expect(hub.opened, ['project:my-flow']);

    await t.pumpWidget(_app(_slots(c, hub: hub)));
    await t.tap(find.byKey(const Key('workflow-save-run-again')));
    await t.pumpAndSettle();
    // no args declared, project scope, no dialog seam: launches directly with the run's args
    expect(c.launches, [
      {'a': 1}
    ]);
  });

  testWidgets('chip without a hub is plain text (no tap target)', (t) async {
    final c = FakeController(
        entry: const SavedWorkflowEntry(name: 'n', scope: SavedWorkflowScope.project));
    await t.pumpWidget(_app(_slots(c, canSave: false)));
    expect(find.byType(InkWell), findsNothing);
  });

  testWidgets('sheet: prefilled name, direct save writes, sheet closes', (t) async {
    t.view.physicalSize = const Size(412, 915);
    t.view.devicePixelRatio = 1.0;
    addTearDown(t.view.reset);
    final c = FakeController();
    await t.pumpWidget(_app(_slots(c)));
    await t.tap(find.byKey(const Key('workflow-save-open')));
    await t.pumpAndSettle();
    expect(find.byKey(const Key('workflow-save-lead')), findsOneWidget);
    expect(find.text('my-flow'), findsWidgets);
    await t.tap(find.byKey(const Key('workflow-save-submit')));
    await t.pumpAndSettle();
    expect(c.saves.single.name, 'my-flow');
    expect(c.saves.single.overwrite, isFalse);
    expect(find.byKey(const Key('workflow-save-submit')), findsNothing);
  });

  testWidgets('sheet: invalid name disables save; taken name asks for overwrite', (t) async {
    t.view.physicalSize = const Size(412, 915);
    t.view.devicePixelRatio = 1.0;
    addTearDown(t.view.reset);
    final c = FakeController()..taken.add('project:my-flow');
    await t.pumpWidget(_app(_slots(c)));
    await t.tap(find.byKey(const Key('workflow-save-open')));
    await t.pumpAndSettle();
    await t.pump(const Duration(milliseconds: 400));
    expect(find.byKey(const Key('workflow-save-overwrite')), findsOneWidget);
    expect(find.text('Overwrite and save as is'), findsOneWidget);
    await t.enterText(find.byType(TextField).first, 'bad name!');
    await t.pump();
    final btn = t.widget<ReevButton>(find.byKey(const Key('workflow-save-submit')));
    expect(btn.onPressed, isNull);
    await t.pump(const Duration(milliseconds: 400));
  });

  testWidgets('sheet: target_exists is not a failure, it arms the overwrite', (t) async {
    t.view.physicalSize = const Size(412, 915);
    t.view.devicePixelRatio = 1.0;
    addTearDown(t.view.reset);
    final c = FakeController()
      ..next = const WorkflowsSaveResult.failed('target_exists');
    await t.pumpWidget(_app(_slots(c)));
    await t.tap(find.byKey(const Key('workflow-save-open')));
    await t.pumpAndSettle();
    await t.tap(find.byKey(const Key('workflow-save-submit')));
    await t.pumpAndSettle();
    expect(find.byKey(const Key('workflow-save-overwrite')), findsOneWidget);
    expect(find.byKey(const Key('workflow-save-failure')), findsNothing);
    c.next = const WorkflowsSaveResult.failed('compile_failed', detail: 'TS2304');
    await t.tap(find.byKey(const Key('workflow-save-submit')));
    await t.pumpAndSettle();
    expect(find.byKey(const Key('workflow-save-failure')), findsOneWidget);
    expect(c.saves.last.overwrite, isTrue);
  });

  testWidgets('remote project: scope locked to project', (t) async {
    t.view.physicalSize = const Size(412, 915);
    t.view.devicePixelRatio = 1.0;
    addTearDown(t.view.reset);
    final c = FakeController(scopeLocked: true);
    await t.pumpWidget(_app(_slots(c, lead: false)));
    await t.tap(find.byKey(const Key('workflow-save-open')));
    await t.pumpAndSettle();
    expect(find.byKey(const Key('workflow-save-lead')), findsNothing);
    expect(find.text('A remote project can only save into the project.'), findsOneWidget);
  });

  const sizes = {
    '390x844': Size(390, 844),
    '412x915': Size(412, 915),
    '430x932': Size(430, 932),
  };
  for (final rtl in [false, true]) {
    for (final e in sizes.entries) {
      testWidgets('save sheet golden ${rtl ? "ar" : "en"} ${e.key}', (t) async {
        t.view.physicalSize = e.value;
        t.view.devicePixelRatio = 1.0;
        addTearDown(t.view.reset);
        final c = FakeController()..taken.add('global:my-flow');
        await t.pumpWidget(_app(_slots(c), rtl: rtl));
        await t.tap(find.byKey(const Key('workflow-save-open')));
        await t.pumpAndSettle();
        await t.pump(const Duration(milliseconds: 400));
        await expectLater(find.byType(MaterialApp),
            matchesGoldenFile('goldens/wf_save_sheet_${rtl ? "ar" : "en"}_${e.key}.png'));
      });
    }
  }
}
