import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_markdown/reev_markdown.dart';

void main() {
  test('MdTheme.fromTheme follows the design type scale (compact base 13)', () {
    final t = ReevTheme.zaiLight();
    final ui = t.extension<ReevTypography>()!.uiFontSize;
    final m = MdTheme.fromTheme(t);
    expect(m.fontSize, ui);
    expect(m.codeFontSize, ui - 1);
    expect(ui, 13);
  });
  test('plain ThemeData keeps markdown defaults', () {
    expect(MdTheme.fromTheme(ThemeData()).fontSize, 15);
  });
}
