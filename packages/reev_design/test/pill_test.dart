import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

Widget _app(
  ThemeData theme,
  TextDirection dir,
  Widget home, {
  double scale = 1,
  bool reduce = true,
}) {
  return MaterialApp(
    theme: theme,
    debugShowCheckedModeBanner: false,
    builder: (context, child) => MediaQuery(
      data: MediaQuery.of(context).copyWith(
        textScaler: TextScaler.linear(scale),
        disableAnimations: reduce,
      ),
      child: Directionality(textDirection: dir, child: child!),
    ),
    home: home,
  );
}

Widget _gallery() => Scaffold(
  body: ListView(
    padding: const EdgeInsets.all(12),
    children: [
      ReevPillList(
        label: 'Models',
        children: [
          ReevPillRow(
            title: 'frontend-design',
            badge: ReevBadge(status: ReevBadgeStatus.idle, label: 'Skill'),
            subtitle:
                'Create distinctive, production-grade interfaces with high design quality.',
            trailing: ReevSwitch(
              value: true,
              dense: true,
              semanticLabel: 'frontend-design',
              onChanged: (_) {},
            ),
          ),
          for (final n in ['Claude Sonnet', 'GPT', 'Gemini'])
            ReevPillRow(
              title: n,
              subtitle: n == 'GPT' ? 'fast' : null,
              leading: const Icon(Icons.memory),
              trailing: const Icon(Icons.chevron_right),
              selected: n == 'GPT',
              onTap: () {},
            ),
        ],
      ),
      const SizedBox(height: 12),
      Wrap(
        spacing: 8,
        children: [
          ReevButton(label: 'Save', onPressed: () {}),
          ReevButton(
            label: 'Retry',
            size: ReevButtonSize.compact,
            variant: ReevButtonVariant.glass,
            onPressed: () {},
          ),
        ],
      ),
    ],
  ),
);

void main() {
  variantTests();
  testWidgets('pill rows: 40 visual strips, 48 pitch, no dividers, no blur', (
    t,
  ) async {
    await t.pumpWidget(
      _app(ReevTheme.zaiDark(), TextDirection.ltr, _gallery()),
    );
    final rows = find.byType(ReevPillRow);
    expect(rows, findsNWidgets(4));
    final a = t.getRect(rows.at(1));
    final b = t.getRect(rows.at(2));
    expect(a.height, 48);
    expect(b.top - a.top, 48);
    expect(find.byType(Divider), findsNothing);
    expect(find.byType(BackdropFilter), findsNothing);
  });

  testWidgets('buttons: visual 38/30, hit >= 44', (t) async {
    await t.pumpWidget(
      _app(ReevTheme.zaiDark(), TextDirection.ltr, _gallery()),
    );
    final save = find.byType(ReevButton).at(0);
    expect(t.getSize(save).height, greaterThanOrEqualTo(44));
    final pill = find.descendant(of: save, matching: find.byType(Container));
    expect(t.getSize(pill.first).height, ReevButtonSize.regularHeight);
  });

  for (final dir in TextDirection.values) {
    for (final scale in [1.0, 2.0]) {
      testWidgets('a11y pill gallery $dir x$scale', (t) async {
        final h = t.ensureSemantics();
        t.view.physicalSize = const Size(900, 1800);
        t.view.devicePixelRatio = 1;
        addTearDown(t.view.reset);
        await t.pumpWidget(
          _app(ReevTheme.zaiLight(), dir, _gallery(), scale: scale),
        );
        await expectLater(t, meetsGuideline(iOSTapTargetGuideline));
        await expectLater(t, meetsGuideline(labeledTapTargetGuideline));
        h.dispose();
      });
      testWidgets('golden pill gallery $dir x$scale', (t) async {
        t.view.physicalSize = const Size(390, 600);
        t.view.devicePixelRatio = 1;
        addTearDown(t.view.reset);
        await t.pumpWidget(
          _app(ReevTheme.zaiDark(), dir, _gallery(), scale: scale),
        );
        await expectLater(
          find.byType(MaterialApp),
          matchesGoldenFile('goldens/pill_${dir.name}_x$scale.png'),
        );
      });
    }
  }
}

void variantTests() {
  testWidgets('row variants: pill/soft glass, flat has no glass', (t) async {
    await t.pumpWidget(
      _app(
        ReevTheme.zaiDark(),
        TextDirection.ltr,
        Scaffold(
          body: Column(
            children: [
              for (final v in ReevRowVariant.values)
                ReevPillRow(title: v.name, variant: v, selected: true),
            ],
          ),
        ),
      ),
    );
    expect(find.byType(ReevFakeGlass), findsNWidgets(2));
    for (final r in find.byType(ReevPillRow).evaluate()) {
      expect(t.getSize(find.byWidget(r.widget)).height, 48);
    }
  });
}
