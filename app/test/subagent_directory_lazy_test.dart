import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_app/shell/subagent_directory_pane.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';

/// The hub returns live and ended runs in one list with no cursor
/// (subagent_runs.rs:173, rpc.rs:1365), so the pane's row count grows with every
/// child a session ever started.
///
/// What this pins is the delegate: before the change the pane was a plain
/// ListView whose children list held a _DirectoryRow per run, so every run was
/// constructed as a widget on every build (SliverChildListDelegate with 303
/// estimated children on this fixture). It is now a builder over flattened
/// rows, so the widget for a row exists only while that row is on screen.
/// Element counts on screen are the same either way - Flutter's list delegate
/// already deferred element creation - so the built-row count below is a record
/// of what is on screen, not a before/after win.
Future<Object?> _manyRuns(String m, Map<String, dynamic> p) async {
  if (m == 'host/subagent-runs/list') {
    return {
      'runs': [
        for (var i = 0; i < 300; i++)
          {
            'id': 'r$i',
            'name': 'run $i',
            'state': i < 150 ? 'running' : 'done',
            'childSessionId': 'c$i',
            'parentSessionId': 'p1',
          },
      ],
    };
  }
  if (m == 'host/subagent-runs/policyGet') return {'thresholdPct': 40};
  return null;
}

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('300 runs build only the rows on screen', (t) async {
    t.view.physicalSize = const Size(390 * 2, 844 * 2);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    await t.pumpWidget(ProviderScope(
      overrides: [hostRpcProvider.overrideWith((_) => _manyRuns)],
      child: MaterialApp(
        debugShowCheckedModeBanner: false,
        locale: const Locale('en'),
        supportedLocales: const [Locale('en'), Locale('ar')],
        localizationsDelegates: AppL10n.delegates,
        theme: ReevTheme.zaiDark(),
        home: Scaffold(
          body: SubagentDirectoryPane(
            parentSessionId: 'p1',
            onOpenChild: (_) {},
          ),
        ),
      ),
    ));
    for (var i = 0; i < 6; i++) {
      await t.pump(const Duration(milliseconds: 100));
    }

    // Both section headers are counted from the whole list, not from the rows
    // that happen to be built.
    expect(find.text('Running · 150'), findsOneWidget);

    final built = find
        .byWidgetPredicate((w) => w is Text && (w.data ?? '').startsWith('run '))
        .evaluate()
        .length;
    // ignore: avoid_print
    print('LAZY_COUNT subagent rows built: $built of 300');
    expect(built, lessThan(40));

    // The regression guard: a builder delegate, not a pre-built children list.
    final list = t.widget<ListView>(find.byType(ListView));
    expect(list.childrenDelegate, isA<SliverChildBuilderDelegate>());
    // The row count is no longer every run: live rows are all listed, but the
    // ended section holds 20 back until "Show 20 more" reveals the rest. On
    // this fixture that is 174 list items - two section headers, the gap, 150
    // live rows, 20 ended rows and the reveal button - so the count grows with
    // the live list only and the ended side stops at a page. What this still
    // pins is the delegate: a builder, never a pre-built children list.
    expect((list.childrenDelegate as SliverChildBuilderDelegate).childCount, 174);
  });
}
