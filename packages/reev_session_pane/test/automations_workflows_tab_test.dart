import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

final _now = DateTime(2026, 12, 2, 10, 30);

Widget _app(Widget home) => MaterialApp(
      locale: const Locale('en'),
      theme: ReevTheme.zaiLight(),
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: const [...GlobalMaterialLocalizations.delegates],
      home: home,
    );

void main() {
  testWidgets('without an injected tab the page is the two pills it always was',
      (t) async {
    await t.pumpWidget(_app(AutomationsScreen(
        source: MockAutomationsSource(now: _now), now: _now)));
    await t.pumpAndSettle();

    expect(find.byKey(const Key('tab-automations')), findsOneWidget);
    expect(find.byKey(const Key('tab-inbox')), findsOneWidget);
    expect(find.byKey(const Key('tab-workflows')), findsNothing);
  });

  testWidgets('an injected tab is a third pill and its body replaces the page body',
      (t) async {
    await t.pumpWidget(_app(AutomationsScreen(
      source: MockAutomationsSource(now: _now),
      now: _now,
      workflowsTabLabel: 'Saved workflows',
      workflowsTab: const Text('the hub body', key: Key('injected-body')),
    )));
    await t.pumpAndSettle();

    expect(find.byKey(const Key('tab-workflows')), findsOneWidget);
    expect(find.text('Saved workflows'), findsOneWidget);
    // Not rendered until selected: the injected body is a lazily built tab, so the hub does not
    // read the archive for a user who never opens it.
    expect(find.byKey(const Key('injected-body')), findsNothing);

    await t.tap(find.byKey(const Key('tab-workflows')));
    await t.pumpAndSettle();
    expect(find.byKey(const Key('injected-body')), findsOneWidget);
    // The add action edits automations; it is not on this tab.
    expect(find.byKey(const Key('auto-new')), findsNothing);

    await t.tap(find.byKey(const Key('tab-automations')));
    await t.pumpAndSettle();
    expect(find.byKey(const Key('injected-body')), findsNothing);
    expect(find.byKey(const Key('auto-new')), findsOneWidget);
  });

  testWidgets('three pills are one height, whatever the labels say', (t) async {
    await t.pumpWidget(_app(AutomationsScreen(
      source: MockAutomationsSource(now: _now),
      now: _now,
      // A phrase, not a word: this is the label that used to make its own pill taller.
      workflowsTabLabel: 'Saved workflows',
      workflowsTab: const SizedBox.shrink(),
    )));
    await t.pumpAndSettle();

    final heights = {
      for (final k in ['tab-automations', 'tab-inbox', 'tab-workflows'])
        t.getSize(find.byKey(Key(k))).height,
    };
    expect(heights.length, 1, reason: 'pills of two heights read as an unfinished row');
  });
}
