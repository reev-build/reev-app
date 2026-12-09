import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_app/shell/saved_workflows_hub.dart';
import 'package:reev_app/shell/saved_workflows_section.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_state/reev_state.dart' show WorkspaceKey;

/// A hub that answers the two commands the section uses and fails loudly on any other: a call
/// this surface has no business making is a bug, not something to fake.
class _Hub {
  _Hub(this.saved);
  final Future<Object?> Function() saved;
  final calls = <String>[];
  final starts = <Map<String, dynamic>>[];

  /// The `workflow` channel takes an argument array (`params: [opts]`), so the fake takes one
  /// too: an object here would be the exact defect this surface was showing the user.
  Future<Object?> call(String method, List<Object?> args) async {
    calls.add(method);
    expect(args, hasLength(1));
    expect((args.single as Map)['cwd'], '/w');
    switch (method) {
      case 'host/workflow/saved':
        return saved();
      case 'host/workflow/start':
        starts.add(args.single as Map<String, dynamic>);
        return {'runId': 'run_7', 'message': 'Started nightly'};
    }
    throw UnimplementedError('the section called $method');
  }
}

Widget _app(_Hub hub, {Locale locale = const Locale('en')}) => ProviderScope(
      overrides: [
        hostRpcArgsProvider.overrideWithValue(hub.call),
        savedWorkflowsHubOverride,
      ],
      child: MaterialApp(
        theme: ReevTheme.zaiDark(),
        locale: locale,
        supportedLocales: AppL10n.supportedLocales,
        localizationsDelegates: AppL10n.delegates,
        home: const Scaffold(
          body: SavedWorkflowsSection(workspace: WorkspaceKey('/w')),
        ),
      ),
    );

Map<String, Object?> _reply() => {
      'workflows': [
        {
          'name': 'nightly',
          'description': 'Audit the repo',
          'args': {
            'depth': {'type': 'number'},
            'scope': {'type': 'string'},
            'note': {'type': 'string'},
            'extra': {'type': 'string'},
          },
          'scope': 'project',
          'path': '/w/.zcode/workflows/nightly.dwf.ts',
        },
        {'name': 'shared', 'description': 'Global sweep', 'scope': 'global', 'path': '/h/shared.dwf.ts'},
      ],
      'invalid': [
        {'path': '/w/.zcode/workflows/broken.dwf.ts', 'reason': 'unterminated: never closed'},
      ],
    };

void main() {
  testWidgets('one read feeds both groups and the files that could not be read', (t) async {
    final hub = _Hub(() async => _reply());
    await t.pumpWidget(_app(hub));
    await t.pumpAndSettle();

    expect(hub.calls, ['host/workflow/saved']);
    expect(find.text('Saved workflows'), findsOneWidget);
    // Global first, then the current project - the order the section renders.
    expect(find.text('Global'), findsOneWidget);
    expect(find.text('Visible from every project'), findsOneWidget);
    expect(find.text('Current'), findsOneWidget);
    expect(find.text('nightly'), findsOneWidget);
    expect(find.text('shared'), findsOneWidget);
    expect(find.text('Audit the repo'), findsOneWidget);
    // Three argument names, then a count for the rest.
    expect(find.text('depth'), findsOneWidget);
    expect(find.text('note'), findsOneWidget);
    expect(find.text('+1'), findsOneWidget);
    expect(find.text('extra'), findsNothing);
    // The invalid half of the same reply, with the host's own reason.
    expect(find.textContaining('broken.dwf.ts'), findsOneWidget);
    expect(find.text('unterminated: never closed'), findsOneWidget);
  });

  testWidgets('Run launches through host/workflow/start and reports the host answer', (t) async {
    final hub = _Hub(() async => _reply());
    await t.pumpWidget(_app(hub));
    await t.pumpAndSettle();

    // A workflow with no declared arguments starts straight from the row.
    await t.tap(find.byKey(const Key('saved-workflow-run-global:shared')));
    await t.pumpAndSettle();

    expect(hub.starts.single,
        {'cwd': '/w', 'name': 'shared', 'scope': 'global'});
    expect(find.text('Started nightly'), findsOneWidget);
  });

  testWidgets('a workflow that declares arguments opens the launch form first', (t) async {
    final hub = _Hub(() async => _reply());
    await t.pumpWidget(_app(hub));
    await t.pumpAndSettle();

    // `nightly` declares four arguments, so Run asks for them instead of launching.
    await t.tap(find.byKey(const Key('saved-workflow-run-project:nightly')));
    await t.pumpAndSettle();

    expect(find.byKey(const Key('workflow-launch-dialog')), findsOneWidget);
    expect(hub.starts, isEmpty);
  });

  testWidgets('a read that fails says why and retries through the same provider', (t) async {
    var attempt = 0;
    final hub = _Hub(() async {
      attempt++;
      if (attempt == 1) throw StateError('host/workflow/saved: no transport');
      return _reply();
    });
    await t.pumpWidget(_app(hub));
    await t.pumpAndSettle();

    expect(find.byKey(const Key('saved-workflows-error')), findsOneWidget);
    expect(find.textContaining('no transport'), findsOneWidget);

    await t.tap(find.byKey(const Key('saved-workflows-retry')));
    await t.pumpAndSettle();

    expect(hub.calls, ['host/workflow/saved', 'host/workflow/saved']);
    expect(find.byKey(const Key('saved-workflows-list')), findsOneWidget);
    expect(find.text('nightly'), findsOneWidget);
  });

  testWidgets('a code with a sentence shows this app\'s words, not the host\'s prose',
      (t) async {
    // What this breaks to fail: the `code` field on an invalid entry. If the hub stops carrying
    // it, the fallback prose renders and both assertions below go red - a test that only asked
    // for "some reason on screen" would pass either way, which is why it asks for the sentence.
    final hub = _Hub(() async => {
          'workflows': <Object>[],
          'invalid': [
            {
              'path': '/w/.zcode/workflows/broken.dwf.ts',
              'reason': 'it could not be read: permission denied',
              'code': 'read_error',
            },
          ],
        });
    await t.pumpWidget(_app(hub));
    await t.pumpAndSettle();

    expect(find.text('File could not be read'), findsOneWidget);
    expect(find.text('it could not be read: permission denied'), findsNothing);
  });

  testWidgets('a code with no sentence here falls back to the host\'s prose',
      (t) async {
    final hub = _Hub(() async => {
          'workflows': <Object>[],
          'invalid': [
            {
              'path': '/w/.zcode/workflows/odd.dwf.ts',
              'reason': 'something a newer host knows about',
              'code': 'a_code_this_build_has_no_sentence_for',
            },
          ],
        });
    await t.pumpWidget(_app(hub));
    await t.pumpAndSettle();

    // Not a blank line and not a key name: the prose the host sent.
    expect(find.text('something a newer host knows about'), findsOneWidget);
  });

  testWidgets('an empty archive says so, and is not an error', (t) async {
    final hub = _Hub(() async => {'workflows': <Object>[], 'invalid': <Object>[]});
    await t.pumpWidget(_app(hub));
    await t.pumpAndSettle();

    expect(find.byKey(const Key('saved-workflows-empty')), findsOneWidget);
    expect(find.byKey(const Key('saved-workflows-error')), findsNothing);
  });
}
