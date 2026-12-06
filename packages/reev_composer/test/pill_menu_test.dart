import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_composer/src/pill_menu.dart';
import 'package:reev_design/reev_design.dart';

/// The composer model menu: providers first, then that provider's models under
/// a back row, "Manage models" pinned at the bottom of both levels, popup
/// capped above the composer and scrolling inside.
void main() {
  const sections = [
    ReevOptionSection(label: 'Z.ai', options: [
      ReevOption(value: 'zai|glm', label: 'GLM-4.6'),
      ReevOption(value: 'zai|air', label: 'GLM-4.5 Air'),
    ]),
    ReevOptionSection(label: 'OpenAI', options: [
      ReevOption(value: 'oa|g5', label: 'GPT-5'),
    ]),
  ];

  Future<void> mount(
    WidgetTester tester,
    List<ReevOptionSection<String>> s, {
    ValueChanged<String>? onSelected,
    bool drill = true,
    bool footer = true,
    TextDirection dir = TextDirection.ltr,
  }) async {
    tester.view.physicalSize = const Size(390 * 2, 700 * 2);
    tester.view.devicePixelRatio = 2;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiDark(),
      builder: (c, child) => Directionality(textDirection: dir, child: child!),
      home: Scaffold(
        body: Align(
          alignment: Alignment.bottomCenter,
          child: Padding(
            padding: const EdgeInsets.all(12),
            child: ComposerPillMenu<String>(
              semanticLabel: 'Model',
              selected: 'zai|glm',
              triggerLabel: 'Model',
              sections: s,
              drillDown: drill,
              footer: footer
                  ? const ReevOption(value: '__manage__', label: 'Manage models')
                  : null,
              onSelected: onSelected ?? (_) {},
            ),
          ),
        ),
      ),
    ));
    await tester.pump();
  }

  testWidgets('first level lists providers only; manage is pinned', (tester) async {
    await mount(tester, sections);
    await tester.tap(find.text('Model'));
    await tester.pumpAndSettle();
    expect(find.text('Z.ai'), findsOneWidget);
    expect(find.text('OpenAI'), findsOneWidget);
    expect(find.text('GLM-4.6'), findsNothing);
    expect(find.text('GPT-5'), findsNothing);
    expect(find.byKey(const ValueKey('composer.menu.back')), findsNothing);
    expect(find.text('Manage models'), findsOneWidget);
  });

  testWidgets('choosing a provider shows its models under a back row', (tester) async {
    await mount(tester, sections);
    await tester.tap(find.text('Model'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Z.ai'));
    await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey('composer.menu.back')), findsOneWidget);
    expect(find.text('Z.ai'), findsOneWidget); // the back row's title
    expect(find.text('GLM-4.6'), findsOneWidget);
    expect(find.text('GLM-4.5 Air'), findsOneWidget);
    expect(find.text('GPT-5'), findsNothing);
    expect(find.text('Manage models'), findsOneWidget); // still pinned
    await tester.tap(find.byKey(const ValueKey('composer.menu.back')));
    await tester.pumpAndSettle();
    expect(find.text('OpenAI'), findsOneWidget);
    expect(find.text('GLM-4.6'), findsNothing);
  });

  testWidgets('a model row reports its value and closes the menu', (tester) async {
    String? picked;
    await mount(tester, sections, onSelected: (v) => picked = v);
    await tester.tap(find.text('Model'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Z.ai'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('GLM-4.5 Air'));
    await tester.pumpAndSettle();
    expect(picked, 'zai|air');
    expect(find.text('Manage models'), findsNothing);
  });

  testWidgets('manage reports its value at both levels', (tester) async {
    final picked = <String>[];
    await mount(tester, sections, onSelected: picked.add);
    await tester.tap(find.text('Model'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Manage models'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Model'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('OpenAI'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Manage models'));
    await tester.pumpAndSettle();
    expect(picked, ['__manage__', '__manage__']);
  });

  testWidgets('one provider: no drill, models listed directly', (tester) async {
    await mount(tester, [sections.first]);
    await tester.tap(find.text('Model'));
    await tester.pumpAndSettle();
    expect(find.text('GLM-4.6'), findsOneWidget);
    expect(find.byKey(const ValueKey('composer.menu.back')), findsNothing);
  });

  testWidgets('long catalog scrolls inside a capped popup, footer stays', (tester) async {
    await mount(tester, [
      for (var p = 0; p < 4; p++)
        ReevOptionSection(label: 'Provider $p', options: [
          for (var m = 0; m < 12; m++) ReevOption(value: 'p$p|m$m', label: 'Model $p-$m'),
        ]),
    ]);
    await tester.tap(find.text('Model'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Provider 1'));
    await tester.pumpAndSettle();
    final footer = tester.getRect(find.byKey(const ValueKey('composer.menu.footer')));
    expect(footer.bottom, lessThan(700));
    expect(footer.top, greaterThan(0));
    await tester.drag(find.text('Model 1-0'), const Offset(0, -1500));
    await tester.pumpAndSettle();
    expect(find.text('Manage models'), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  // "Back" points left in LTR and right in RTL. chevron_left already carries
  // IconData.matchTextDirection, so the framework mirrors it from the ambient
  // Directionality (flutter/lib/src/widgets/icon.dart:333) and the row must
  // keep ONE logical glyph. The old version of this test asserted the widget's
  // IconData was chevron_right in RTL, which is the double flip itself: that
  // glyph mirrors again and points left, the wrong way. Assert what is drawn.
  Future<void> backChevron(WidgetTester tester, TextDirection dir) async {
    await mount(tester, sections, dir: dir);
    await tester.tap(find.text('Model'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Z.ai'));
    await tester.pumpAndSettle();
    final back = find.byKey(const ValueKey('composer.menu.back'));
    final icon = tester.widget<Icon>(
        find.descendant(of: back, matching: find.byType(Icon)));
    expect(icon.icon, Icons.chevron_left,
        reason: '$dir: the logical glyph is the same in both directions');
    final mirrored = tester
        .widgetList<Transform>(find.descendant(of: back, matching: find.byType(Transform)))
        .any((t) => t.transform.storage[0] < 0);
    expect(mirrored, dir == TextDirection.rtl,
        reason: '$dir: the framework mirrors the glyph in RTL only');
  }

  testWidgets('back chevron points left in ltr', (tester) async {
    await backChevron(tester, TextDirection.ltr);
  });

  testWidgets('back chevron points right in rtl', (tester) async {
    await backChevron(tester, TextDirection.rtl);
  });

  testWidgets('popup width is capped and the long list scrolls, footer stays', (tester) async {
    final many = [
      for (var p = 0; p < 14; p++)
        ReevOptionSection<String>(label: 'Provider $p', options: [
          for (var m = 0; m < 3; m++)
            ReevOption(value: 'p$p|m$m', label: 'Model $p-$m'),
        ]),
    ];
    await mount(tester, many);
    await tester.tap(find.text('Model'));
    await tester.pumpAndSettle();
    final footer = tester.getRect(find.byKey(const ValueKey('composer.menu.footer')));
    expect(find.text('Provider 13').hitTestable(), findsNothing);
    final first = tester.getRect(find.text('Provider 0'));
    expect(first.width, lessThan(261));
    await tester.drag(find.text('Provider 0'), const Offset(0, -1500));
    await tester.pumpAndSettle();
    expect(tester.getRect(find.byKey(const ValueKey('composer.menu.footer'))), footer);
    expect(find.text('Provider 13').hitTestable(), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  testWidgets('semantics carries the folded level as the value', (tester) async {
    final h = tester.ensureSemantics();
    await tester.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiDark(),
      home: Scaffold(
        body: ComposerPillMenu<String>(
          semanticLabel: 'Model',
          selected: 'a',
          triggerLabel: 'GLM',
          triggerSuffix: 'low',
          collapsed: true,
          sections: const [
            ReevOptionSection(options: [ReevOption(value: 'a', label: 'GLM')]),
          ],
          onSelected: (_) {},
        ),
      ),
    ));
    await tester.pump();
    final n = tester.getSemantics(find.bySemanticsLabel(RegExp('Model: GLM')));
    expect(n.label, contains('GLM'));
    expect(n.value, 'low');
    h.dispose();
  });

  // Direction icons: the drill-down chevron carries matchTextDirection too, so
  // a hand-picked glyph double-flipped and pointed outward in Arabic. One
  // logical glyph in both directions, mirrored by the framework.
  Future<void> drillChevron(WidgetTester tester, TextDirection dir) async {
    await mount(tester, sections, dir: dir);
    await tester.tap(find.text('Model'));
    await tester.pumpAndSettle();

    final drill = tester.widgetList<Icon>(find.byIcon(Icons.chevron_right));
    expect(drill, isNotEmpty, reason: '$dir: drill chevron present');
    for (final icon in drill) {
      expect(icon.icon!.matchTextDirection, isTrue,
          reason: '$dir: the framework mirrors chevron_right itself');
    }
    expect(find.byIcon(Icons.chevron_left), findsNothing,
        reason: '$dir: no hand-picked left chevron on the provider list');
  }

  testWidgets('drill chevron is one logical glyph in ltr', (tester) async {
    await drillChevron(tester, TextDirection.ltr);
  });

  testWidgets('drill chevron is one logical glyph in rtl', (tester) async {
    await drillChevron(tester, TextDirection.rtl);
  });
}
