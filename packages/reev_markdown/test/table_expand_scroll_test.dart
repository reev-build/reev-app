import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart' show ReevTheme;
import 'package:reev_markdown/reev_markdown.dart';

const _wide = '''| Step | Tool | Note |
|:---|:---:|---:|
| 1 | read_file | a long explanation that runs past the column when the cells do not wrap |
| 2 | bash | ok |
''';

const _narrow = '''| a | b |
|---|---|
| 1 | 2 |
''';

Widget _host(
  String md, {
  double padding = 12,
  TextDirection dir = TextDirection.ltr,
}) {
  return MaterialApp(
    debugShowCheckedModeBanner: false,
    theme: ReevTheme.zaiLight(),
    home: Directionality(
      textDirection: dir,
      child: Scaffold(
        body: SingleChildScrollView(
          padding: EdgeInsets.symmetric(horizontal: padding, vertical: 12),
          child: MarkdownView(text: md, context: const MdContext()),
        ),
      ),
    ),
  );
}

const _expand = 'Expand table scroll area';
const _collapse = 'Collapse table scroll area';
const _wrap = 'Toggle cell wrap';

double _frameWidth(WidgetTester t) =>
    t.getSize(find.byKey(const ValueKey('table-frame'))).width;

void main() {
  setUp(() {
    // 400 wide, tall enough for a three-row table plus toolbar.
    TestWidgetsFlutterBinding.ensureInitialized();
  });

  testWidgets('a table that fits its column offers no scroll-area toggle', (
    t,
  ) async {
    t.view.physicalSize = const Size(400 * 2, 800 * 2);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    await t.pumpWidget(_host(_narrow));
    await t.pumpAndSettle();
    expect(find.byTooltip(_wrap), findsOneWidget);
    expect(find.byTooltip(_expand), findsNothing);
  });

  testWidgets(
    'an overflowing table offers it, and expanding widens the frame',
    (t) async {
      t.view.physicalSize = const Size(400 * 2, 800 * 2);
      t.view.devicePixelRatio = 2;
      addTearDown(t.view.reset);
      await t.pumpWidget(_host(_wide));
      await t.pumpAndSettle();
      // The wrapped table still runs past the column, and the column leaves a
      // gutter, so the control is offered before wrap is touched.
      expect(find.byTooltip(_expand), findsOneWidget);

      await t.tap(find.byTooltip(_wrap));
      await t.pumpAndSettle();
      expect(find.byTooltip(_expand), findsOneWidget);

      final collapsed = _frameWidth(t);
      expect(collapsed, closeTo(400 - 24, 0.5));

      await t.tap(find.byTooltip(_expand));
      await t.pumpAndSettle();
      // The frame takes the 12px end gutter the column left it.
      expect(_frameWidth(t), closeTo(collapsed + 12, 0.5));
      expect(find.byTooltip(_collapse), findsOneWidget);
      expect(find.byTooltip(_expand), findsNothing);

      await t.tap(find.byTooltip(_collapse));
      await t.pumpAndSettle();
      expect(_frameWidth(t), closeTo(collapsed, 0.5));
      expect(find.byTooltip(_expand), findsOneWidget);
    },
  );

  testWidgets('a column with no gutter gains nothing and offers nothing', (
    t,
  ) async {
    t.view.physicalSize = const Size(400 * 2, 800 * 2);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    await t.pumpWidget(_host(_wide, padding: 0));
    await t.pumpAndSettle();
    await t.tap(find.byTooltip(_wrap));
    await t.pumpAndSettle();
    expect(find.byTooltip(_expand), findsNothing);
  });

  testWidgets('in a right-to-left table the toggle still earns its place', (
    t,
  ) async {
    t.view.physicalSize = const Size(400 * 2, 800 * 2);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    await t.pumpWidget(_host(_wide, dir: TextDirection.rtl));
    await t.pumpAndSettle();
    expect(find.byTooltip(_expand), findsOneWidget);
    final collapsed = _frameWidth(t);
    await t.tap(find.byTooltip(_expand));
    await t.pumpAndSettle();
    expect(_frameWidth(t), closeTo(collapsed + 12, 0.5));
  });
}
