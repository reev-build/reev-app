import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_app/shell/saved_workflow_launch_dialog.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_state/reev_state.dart' show Json, WorkspaceKey;

class _Hub {
  final starts = <Map<String, dynamic>>[];
  Future<Object?> call(String method, List<Object?> args) async {
    if (method == 'host/workflow/start') {
      starts.add(args.single as Map<String, dynamic>);
      return {'runId': 'run_9', 'message': 'Started'};
    }
    throw UnimplementedError('the dialog called $method');
  }
}

Widget _app(_Hub hub, Json workflow) => ProviderScope(
      overrides: [hostRpcArgsProvider.overrideWithValue(hub.call)],
      child: MaterialApp(
        theme: ReevTheme.zaiDark(),
        locale: const Locale('en'),
        supportedLocales: AppL10n.supportedLocales,
        localizationsDelegates: AppL10n.delegates,
        home: Scaffold(
          body: Builder(
            builder: (c) => TextButton(
              key: const Key('open'),
              onPressed: () => showSavedWorkflowLaunchDialog(c,
                  workflow: workflow, workspace: const WorkspaceKey('/w')),
              child: const Text('open'),
            ),
          ),
        ),
      ),
    );

Json _wf(Map<String, dynamic> args) => {
      'id': 'project:audit',
      'name': 'audit',
      'description': 'Audit the repo',
      'scope': 'project',
      'args': args,
    };

Future<void> _open(WidgetTester t, _Hub hub, Json wf) async {
  await t.pumpWidget(_app(hub, wf));
  await t.pumpAndSettle();
  await t.tap(find.byKey(const Key('open')));
  await t.pumpAndSettle();
}

void main() {
  testWidgets('one control per type, defaults prefilled, boolean always sent', (t) async {
    final hub = _Hub();
    await _open(t, hub, _wf({
      'depth': {'type': 'number', 'default': 2},
      'flag': {'type': 'boolean', 'default': false},
      'note': {'type': 'string'},
      'bag': {'type': 'json'},
    }));

    // A boolean is a switch, not a text field.
    expect(find.byKey(const Key('workflow-launch-arg-flag')), findsOneWidget);
    expect(find.byType(Switch), findsOneWidget);
    // The declared default is in the control, not a placeholder.
    final depth = t.widget<TextField>(find.byKey(const Key('workflow-launch-arg-depth')));
    expect(depth.controller!.text, '2');

    await t.tap(find.byKey(const Key('workflow-launch-submit')));
    await t.pumpAndSettle();

    // note and bag were left empty: omitted so the server backfills. flag is sent even as false.
    expect(hub.starts.single['args'], {'depth': 2, 'flag': false});
    expect(hub.starts.single['name'], 'audit');
    expect(hub.starts.single['scope'], 'project');
  });

  testWidgets('required with no default blocks the launch and says why on the row', (t) async {
    final hub = _Hub();
    await _open(t, hub, _wf({
      'must': {'type': 'string', 'required': true},
    }));

    await t.tap(find.byKey(const Key('workflow-launch-submit')));
    await t.pumpAndSettle();

    expect(hub.starts, isEmpty);
    expect(find.byKey(const Key('workflow-launch-arg-error-must')), findsOneWidget);
    expect(find.byKey(const Key('workflow-launch-dialog')), findsOneWidget);
    // The first bad row takes focus, so the user lands on the field they have to fix.
    final field = t.widget<TextField>(find.byKey(const Key('workflow-launch-arg-must')));
    expect(field.focusNode!.hasFocus, isTrue);
  });

  testWidgets('the middle only takes the space at three or more rows', (t) async {
    final hub = _Hub();
    await _open(t, hub, _wf({
      'a': {'type': 'string'},
      'b': {'type': 'string'},
    }));
    final two = t
        .widget<ConstrainedBox>(find.byKey(const Key('workflow-launch-args')))
        .constraints
        .minHeight;
    expect(two, 0);

    await t.tap(find.byKey(const Key('workflow-launch-cancel')));
    await t.pumpAndSettle();
    await _open(t, hub, _wf({
      'a': {'type': 'string'},
      'b': {'type': 'string'},
      'c': {'type': 'string'},
    }));
    final three = t
        .widget<ConstrainedBox>(find.byKey(const Key('workflow-launch-args')))
        .constraints
        .minHeight;
    // Three rows is the threshold: below it the middle shrinks to its content, at and above it the
    // middle scrolls instead of pushing the title and the buttons out of the viewport.
    expect(three, 96);
  });
}
