// The directory's two catalogue-named statuses and its ended-section reveal.
//
// `blocked` and `lost` are values the catalogue already names. Neither may
// fall through to running: a blocked run cannot proceed, so a Stop control on
// it is the wrong affordance, and a lost run is gone and must sit with the
// ended rows rather than in the Running section with a live Stop button.
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_app/shell/subagent_directory_pane.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';

List<Map<String, Object?>> _runs = const [];

Future<Object?> _rpc(String m, Map<String, dynamic> p) async {
  if (m == 'host/subagent-runs/list') return {'runs': _runs};
  if (m == 'host/subagent-runs/policyGet') return {'thresholdPct': 40};
  return null;
}

Future<void> _pump(WidgetTester t, {Locale locale = const Locale('en')}) async {
  t.view.physicalSize = const Size(390 * 2, 844 * 2);
  t.view.devicePixelRatio = 2;
  addTearDown(t.view.reset);
  await t.pumpWidget(ProviderScope(
    overrides: [hostRpcProvider.overrideWith((_) => _rpc)],
    child: MaterialApp(
      debugShowCheckedModeBanner: false,
      locale: locale,
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: AppL10n.delegates,
      theme: ReevTheme.zaiDark(),
      home: const Scaffold(
        body: SubagentDirectoryPane(parentSessionId: 'p1', onOpenChild: _noop),
      ),
    ),
  ));
  for (var i = 0; i < 6; i++) {
    await t.pump(const Duration(milliseconds: 100));
  }
}

void _noop(String _) {}

int _itemCount(WidgetTester t) {
  final lv = t.widget<ListView>(find.byType(ListView));
  final d = lv.childrenDelegate as SliverChildBuilderDelegate;
  return d.childCount!;
}

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('a blocked run says Blocked, stays live, and carries no Stop',
      (t) async {
    _runs = [
      {
        'id': 'r1',
        'name': 'Waiting on approval',
        'state': 'blocked',
        'childSessionId': 'c1',
        'parentSessionId': 'p1',
      },
    ];
    await _pump(t);
    expect(find.text('Running · 1'), findsOneWidget);
    expect(find.text('Blocked'), findsOneWidget);
    // The control a running row would carry is what must not appear here.
    expect(find.byIcon(Icons.stop_circle_outlined), findsNothing);
  });

  testWidgets('a lost run sits with the ended rows, not the live ones',
      (t) async {
    _runs = [
      {
        'id': 'r1',
        'name': 'Child that vanished',
        'state': 'lost',
        'childSessionId': 'c1',
        'parentSessionId': 'p1',
      },
    ];
    await _pump(t);
    expect(find.text('Ended · 1'), findsOneWidget);
    expect(find.text('Lost'), findsOneWidget);
    expect(find.byIcon(Icons.stop_circle_outlined), findsNothing);
  });

  testWidgets('the ended section reveals what already arrived', (t) async {
    _runs = [
      for (var i = 0; i < 25; i++)
        {
          'id': 'r$i',
          'name': 'Run $i',
          'state': 'done',
          'childSessionId': 'c$i',
          'parentSessionId': 'p1',
        },
    ];
    await _pump(t);
    expect(find.text('Ended · 25'), findsOneWidget);
    final before = _itemCount(t);
    expect(before, 25);
    // The button is the last row, so it starts below the fold.
    await t.scrollUntilVisible(find.text('Show 20 more'), 300,
        scrollable: find.byType(Scrollable).first);
    await t.tap(find.text('Show 20 more'));
    await t.pump();
    // The reveal is client-side, from the list the hub already sent, so no
    // fetch happens. 25 items before (two section headers, the empty running
    // note, the gap, 20 ended rows and the button) become 29: the five held
    // back rows arrive and the button row is gone.
    expect(_itemCount(t), 29);
    expect(find.text('Show 20 more'), findsNothing);
  });

  testWidgets('a state the build does not name draws as itself, with no Stop',
      (t) async {
    _runs = [
      {
        'id': 'r1',
        'name': 'Child from a newer host',
        'state': 'quarantined',
        'childSessionId': 'c1',
        'parentSessionId': 'p1',
      },
    ];
    await _pump(t);
    // The row is there and says the word the host sent, rather than claiming
    // the child is running.
    expect(find.text('quarantined'), findsOneWidget);
    expect(find.text('Running'), findsNothing);
    expect(find.byIcon(Icons.stop_circle_outlined), findsNothing);
  });

  testWidgets('both statuses read in Arabic', (t) async {
    _runs = [
      {
        'id': 'r1',
        'name': 'a',
        'state': 'blocked',
        'childSessionId': 'c1',
        'parentSessionId': 'p1',
      },
      {
        'id': 'r2',
        'name': 'b',
        'state': 'lost',
        'childSessionId': 'c2',
        'parentSessionId': 'p1',
      },
    ];
    await _pump(t, locale: const Locale('ar'));
    expect(find.text('محظور'), findsOneWidget);
    expect(find.text('مفقود'), findsOneWidget);
  });
}
