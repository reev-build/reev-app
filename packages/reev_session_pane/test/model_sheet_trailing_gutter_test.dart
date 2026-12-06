// The selected model's checkmark sits at the trailing edge of its row with a
// 13.2 px gutter. That gutter is a physical inset on the row, so under RTL the
// row reverses and the inset has to follow the row: the check must keep the
// same distance from the edge it now sits against. This asserts the symmetry
// rather than the number, so it does not care what the sheet's own padding is.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/src/widgets/model_sheet.dart';

const _provider = ModelSheetProviderEntry(id: 'regolo', label: 'regolo', chip: 'API');
const _models = [
  ModelSheetEntry(id: 'glm', label: 'glm5.2'),
  ModelSheetEntry(id: 'deepseek', label: 'deepseek-v4.1-flash'),
];

Widget _host(TextDirection dir) => MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ReevTheme.zaiDark(),
      home: MediaQuery(
        data: const MediaQueryData(size: Size(360, 800)),
        child: Directionality(
          textDirection: dir,
          child: const Scaffold(
            body: ModelSheet(
              provider: _provider,
              models: _models,
              providers: [_provider],
              selectedModelId: 'deepseek',
              activeProviderId: 'regolo',
            ),
          ),
        ),
      ),
    );

double _nearestEdgeGap(WidgetTester t, Rect sheet, Rect child) {
  final l = child.left - sheet.left;
  final r = sheet.right - child.right;
  return l < r ? l : r;
}

void main() {
  testWidgets('the selected check keeps its trailing gutter when the sheet mirrors',
      (t) async {
    await t.pumpWidget(_host(TextDirection.ltr));
    await t.pump(const Duration(milliseconds: 200));
    final sheetLtr = t.getRect(find.byType(ModelSheet));
    final checkLtr = t.getRect(find.byIcon(Icons.check).first);
    final gapLtr = _nearestEdgeGap(t, sheetLtr, checkLtr);

    await t.pumpWidget(_host(TextDirection.rtl));
    await t.pump(const Duration(milliseconds: 200));
    final sheetRtl = t.getRect(find.byType(ModelSheet));
    final checkRtl = t.getRect(find.byIcon(Icons.check).first);
    final gapRtl = _nearestEdgeGap(t, sheetRtl, checkRtl);

    expect(sheetRtl.contains(checkRtl.center), isTrue,
        reason: 'the check left the sheet: ' + checkRtl.toString());
    expect(gapRtl, closeTo(gapLtr, 0.5),
        reason: 'ltr gutter ' +
            gapLtr.toString() +
            ' but rtl gutter ' +
            gapRtl.toString() +
            ' - the trailing inset did not follow the row into RTL');
  });
}
