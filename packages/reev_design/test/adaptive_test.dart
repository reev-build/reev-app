import 'dart:ui' show DisplayFeature, DisplayFeatureState, DisplayFeatureType;

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

Widget _pane(String label, Color c) => ColoredBox(
  color: c,
  child: Center(child: Text(label, key: ValueKey(label))),
);

Widget _host(
  Size size,
  TextDirection dir, {
  List<DisplayFeature> features = const [],
  bool secondaryOnly = false,
  EdgeInsets padding = EdgeInsets.zero,
  Widget Function(Widget)? wrap,
}) {
  final two = ReevTwoPane(
    primary: _pane('session', const Color(0xFF2B4C7E)),
    secondary: _pane('files', const Color(0xFF3E7C59)),
    showSecondaryWhenNarrow: secondaryOnly,
  );
  return MediaQuery(
    data: MediaQueryData(
      size: size,
      displayFeatures: features,
      viewPadding: padding,
      padding: padding,
    ),
    child: Directionality(
      textDirection: dir,
      child: Theme(data: ReevTheme.zaiDark(), child: wrap?.call(two) ?? two),
    ),
  );
}

void _view(WidgetTester t, Size s) {
  t.view.physicalSize = s;
  t.view.devicePixelRatio = 1;
  addTearDown(t.view.reset);
}

void main() {
  test('width classes at the breakpoints', () {
    expect(ReevWindow.widthClassOf(360), ReevWidthClass.compact);
    expect(ReevWindow.widthClassOf(599.9), ReevWidthClass.compact);
    expect(ReevWindow.widthClassOf(600), ReevWidthClass.medium);
    expect(ReevWindow.widthClassOf(719.9), ReevWidthClass.medium);
    expect(ReevWindow.widthClassOf(720), ReevWidthClass.twoPane);
    expect(ReevWindow.widthClassOf(1099), ReevWidthClass.twoPane);
    expect(ReevWindow.widthClassOf(1100), ReevWidthClass.expanded);
  });

  test('window facts: landscape phone is two-pane and short', () {
    final w = ReevWindow.fromMediaQuery(
      const MediaQueryData(size: Size(915, 412)),
    );
    expect(w.landscape, isTrue);
    expect(w.heightClass, ReevHeightClass.compact);
    expect(w.isTwoPane, isTrue);
    final p = ReevWindow.fromMediaQuery(
      const MediaQueryData(size: Size(412, 915)),
    );
    expect(p.landscape, isFalse);
    expect(p.heightClass, ReevHeightClass.regular);
    expect(p.isTwoPane, isFalse);
  });

  testWidgets('phone: primary only, or secondary when asked', (t) async {
    _view(t, const Size(412, 915));
    await t.pumpWidget(_host(const Size(412, 915), TextDirection.ltr));
    expect(find.byKey(const ValueKey('session')), findsOneWidget);
    expect(find.byKey(const ValueKey('files')), findsNothing);
    _view(t, const Size(412, 915));
    await t.pumpWidget(
      _host(const Size(412, 915), TextDirection.ltr, secondaryOnly: true),
    );
    expect(find.byKey(const ValueKey('files')), findsOneWidget);
    expect(find.byKey(const ValueKey('session')), findsNothing);
  });

  testWidgets('719 is single pane, 720 is two panes', (t) async {
    _view(t, const Size(719, 800));
    await t.pumpWidget(_host(const Size(719, 800), TextDirection.ltr));
    expect(find.byKey(const ValueKey('files')), findsNothing);
    _view(t, const Size(720, 800));
    await t.pumpWidget(_host(const Size(720, 800), TextDirection.ltr));
    expect(find.byKey(const ValueKey('files')), findsOneWidget);
  });

  for (final dir in TextDirection.values) {
    testWidgets('two-pane order and width (${dir.name})', (t) async {
      _view(t, const Size(1024, 768));
      await t.pumpWidget(_host(const Size(1024, 768), dir));
      final s = t.getRect(find.byKey(const ValueKey('session')));
      final f = t.getRect(find.byKey(const ValueKey('files')));
      if (dir == TextDirection.ltr) {
        expect(s.center.dx, lessThan(f.center.dx));
      } else {
        expect(s.center.dx, greaterThan(f.center.dx));
      }
      final w = t
          .getSize(
            find
                .ancestor(
                  of: find.byKey(const ValueKey('files')),
                  matching: find.byType(ColoredBox),
                )
                .first,
          )
          .width;
      expect(w, closeTo(1024 * ReevBreakpoints.secondaryFraction, 1));
    });

    testWidgets('divider resizes the files pane within limits (${dir.name})', (
      t,
    ) async {
      _view(t, const Size(1024, 768));
      await t.pumpWidget(_host(const Size(1024, 768), dir));
      final divider = find.byType(ReevSplitDivider);
      Future<double> width() async => t
          .getSize(
            find
                .ancestor(
                  of: find.byKey(const ValueKey('files')),
                  matching: find.byType(ColoredBox),
                )
                .first,
          )
          .width;
      final before = await width();
      // Drag toward the files pane edge (start of files): it grows.
      final grow = dir == TextDirection.ltr
          ? const Offset(-80, 0)
          : const Offset(80, 0);
      await t.drag(divider, grow);
      await t.pump();
      expect(await width(), greaterThan(before));
      // Huge drag stops at the max.
      await t.drag(divider, grow * 20);
      await t.pump();
      expect(await width(), lessThanOrEqualTo(ReevBreakpoints.secondaryMax));
      // And at the min the other way.
      await t.drag(divider, -grow * 40);
      await t.pump();
      expect(await width(), greaterThanOrEqualTo(ReevBreakpoints.secondaryMin));
    });
  }

  testWidgets('vertical fold splits the panes at the hinge (LTR)', (t) async {
    const hinge = DisplayFeature(
      bounds: Rect.fromLTWH(336, 0, 24, 841),
      type: DisplayFeatureType.hinge,
      state: DisplayFeatureState.postureHalfOpened,
    );
    _view(t, const Size(696, 841));
    await t.pumpWidget(
      _host(const Size(696, 841), TextDirection.ltr, features: [hinge]),
    );
    final s = t.getRect(find.byKey(const ValueKey('session')));
    final f = t.getRect(find.byKey(const ValueKey('files')));
    expect(s.center.dx, lessThan(336));
    expect(f.center.dx, greaterThan(360));
    expect(find.byType(ReevSplitDivider), findsNothing);
  });

  testWidgets('horizontal fold stacks the panes (table top)', (t) async {
    const hinge = DisplayFeature(
      bounds: Rect.fromLTWH(0, 400, 700, 20),
      type: DisplayFeatureType.hinge,
      state: DisplayFeatureState.postureHalfOpened,
    );
    _view(t, const Size(700, 820));
    await t.pumpWidget(
      _host(const Size(700, 820), TextDirection.ltr, features: [hinge]),
    );
    final s = t.getRect(find.byKey(const ValueKey('session')));
    final f = t.getRect(find.byKey(const ValueKey('files')));
    expect(s.center.dy, lessThan(400));
    expect(f.center.dy, greaterThan(420));
  });

  testWidgets('side insets are directional', (t) async {
    late EdgeInsetsDirectional ltr;
    late EdgeInsetsDirectional rtl;
    for (final dir in TextDirection.values) {
      await t.pumpWidget(
        MediaQuery(
          data: const MediaQueryData(
            viewPadding: EdgeInsets.only(left: 48, right: 0),
          ),
          child: Directionality(
            textDirection: dir,
            child: Builder(
              builder: (c) {
                final v = reevSideInsets(c);
                if (dir == TextDirection.ltr) ltr = v;
                if (dir == TextDirection.rtl) rtl = v;
                return const SizedBox();
              },
            ),
          ),
        ),
      );
    }
    expect(ltr.start, 48);
    expect(ltr.end, 0);
    expect(rtl.start, 0);
    expect(rtl.end, 48);
  });

  testWidgets('readable width caps wide content', (t) async {
    _view(t, const Size(1000, 700));
    await t.pumpWidget(
      const Directionality(
        textDirection: TextDirection.ltr,
        child: ReevReadableWidth(
          child: SizedBox(key: ValueKey('c'), height: 10, width: 5000),
        ),
      ),
    );
    expect(t.getSize(find.byKey(const ValueKey('c'))).width, 720);
  });

  // Goldens: landscape phone, tablet, foldable (unfolded), both directions.
  final scenes = <String, (Size, List<DisplayFeature>)>{
    'landscape_phone': (const Size(915, 412), const []),
    'tablet_portrait': (const Size(800, 1280), const []),
    'tablet_landscape': (const Size(1280, 800), const []),
    'fold_book': (
      const Size(696, 841),
      const [
        DisplayFeature(
          bounds: Rect.fromLTWH(336, 0, 24, 841),
          type: DisplayFeatureType.hinge,
          state: DisplayFeatureState.postureHalfOpened,
        ),
      ],
    ),
  };
  scenes.forEach((name, scene) {
    for (final dir in TextDirection.values) {
      testWidgets('adaptive $name ${dir.name}', (t) async {
        final (size, features) = scene;
        t.view.physicalSize = size * 2;
        t.view.devicePixelRatio = 2;
        addTearDown(t.view.reset);
        await t.pumpWidget(
          MaterialApp(
            debugShowCheckedModeBanner: false,
            theme: ReevTheme.zaiDark(),
            builder: (c, child) => MediaQuery(
              data: MediaQuery.of(c).copyWith(displayFeatures: features),
              child: Directionality(textDirection: dir, child: child!),
            ),
            home: Scaffold(
              body: ReevAdaptiveBuilder(
                builder: (context, w) => ReevSafeSides(
                  child: ReevTwoPane(
                    primary: _Demo(
                      title: dir == TextDirection.rtl ? 'الجلسة' : 'Session',
                      compactHeight: w.heightClass == ReevHeightClass.compact,
                      readable: true,
                    ),
                    secondary: _Demo(
                      title: dir == TextDirection.rtl ? 'الملفات' : 'Files',
                      compactHeight: w.heightClass == ReevHeightClass.compact,
                    ),
                  ),
                ),
              ),
            ),
          ),
        );
        await t.pump(const Duration(milliseconds: 300));
        expect(t.takeException(), isNull);
        await expectLater(
          find.byType(MaterialApp),
          matchesGoldenFile('goldens/adaptive_${name}_${dir.name}.png'),
        );
      });
    }
  });
}

class _Demo extends StatelessWidget {
  const _Demo({
    required this.title,
    this.compactHeight = false,
    this.readable = false,
  });
  final String title;
  final bool compactHeight;
  final bool readable;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final body = ListView(
      padding: const EdgeInsetsDirectional.all(ReevSpacing.s3),
      children: [
        for (var i = 0; i < 12; i++)
          Padding(
            padding: const EdgeInsetsDirectional.only(bottom: ReevSpacing.s2),
            child: ReevPillRow(
              title: '$title ${i + 1}',
              leading: const Icon(Icons.description_outlined),
            ),
          ),
      ],
    );
    return ColoredBox(
      color: c.background,
      child: Column(
        children: [
          Container(
            height: compactHeight ? 44 : 56,
            color: c.header,
            alignment: AlignmentDirectional.centerStart,
            padding: const EdgeInsetsDirectional.symmetric(
              horizontal: ReevSpacing.s4,
            ),
            child: BidiText(
              title,
              style: context.typography.lg.copyWith(color: c.foreground),
            ),
          ),
          Expanded(child: readable ? ReevReadableWidth(child: body) : body),
        ],
      ),
    );
  }
}
