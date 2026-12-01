import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';
import 'test_fonts.dart';

void main() {
  setUpAll(loadTestFonts);
  testWidgets('cards pick up the Reev dark theme from the app, no explicit colors',
      (t) async {
    late ToolCardColors dark, light;
    Widget app(ThemeData th, void Function(ToolCardColors) f) => MaterialApp(
      debugShowCheckedModeBanner: false,
        theme: th,
        home: Builder(builder: (ctx) {
          f(ToolCardTheme.of(ctx));
          expect(ToolCardTheme.of(ctx).foreground, ctx.colors.foreground);
          return const SizedBox();
        }));
    await t.pumpWidget(app(ReevTheme.zaiDark(), (c) => dark = c));
    await t.pumpWidget(app(ReevTheme.zaiLight(), (c) => light = c));
    await t.pumpAndSettle();
    expect(dark.foreground, ReevColors.zaiDark.foreground);
    expect(light.foreground, ReevColors.zaiLight.foreground);
    expect(dark.panel, isNot(light.panel));
  });
}
