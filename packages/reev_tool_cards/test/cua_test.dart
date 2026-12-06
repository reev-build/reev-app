import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';
import 'package:reev_design/reev_design.dart';
import 'test_fonts.dart';
import 'support/strings.dart';

const _p = 'mcp__plugin_zcode-cua_computer-use__';
ToolCallRow r(String n, Map<String, Object?> input, String status,
        {String? out, Map<String, Object?>? display, String? err}) =>
    ToolCallRow.fromJson({
      'toolCallId': '$n${input.hashCode}',
      'toolName': '$_p$n',
      'status': status,
      'input': input,
      'output': {'text': out ?? '', if (display != null) 'display': display},
      if (err != null) 'error': {'message': err},
    });

List<ToolCallRow> rows() => [
      r('get_app_state', {'app': {'name': 'Safari', 'bundle_id': 'com.apple.Safari'}}, 'success',
          out: '{"app":{"name":"Safari","bundle_id":"com.apple.Safari"},"state_id":"s-9","window":{"title":"Docs"},"changes":{"added_count":3,"removed_count":1}}'),
      r('left_click', {'app': {'name': 'Safari'}, 'target': {'type': 'element', 'index': 7}}, 'success',
          out: 'app: com.apple.Safari pid=1 "Safari"\n[7] button 7\n[8] text = Save'),
      r('key', {'app': {'name': 'Safari'}, 'key': 'cmd+shift+t'}, 'success', out: '{}'),
      r('list_apps', {}, 'success', out: '[{"name":"Safari","active":true},{"name":"Notes"}]'),
      r('request_access', {}, 'success',
          out: '{"accessibility":{"status_after":"granted"},"screen_recording":"denied","platform":"macos","backend":"helper"}'),
      r('left_click', {'app': {'name': 'Safari'}, 'target': {'type': 'coordinate', 'x': 10, 'y': 20}}, 'error',
          out: 'Error executing tool {"error":"element_stale","state_id":"s-8"}', err: 'stale'),
    ];

void main() {
  setUpAll(loadTestFonts);
  final reg = ToolRendererRegistry();
  for (final ar in [false, true]) {
    for (final w in [390.0, 412.0, 430.0]) {
      testWidgets('cua ${ar ? 'ar' : 'en'} $w', (t) async {
        t.view.physicalSize = Size(w, 2200);
        t.view.devicePixelRatio = 1;
        addTearDown(t.view.reset);
        final ctx = ToolContext(workspacePath: '/ws', l10n: ToolStrings(ar ? 'ar' : 'en'));
        final rs = rows();
        await t.pumpWidget(MaterialApp(
          theme: ReevTheme.zaiLight(),
          home: Directionality(
            textDirection: ar ? TextDirection.rtl : TextDirection.ltr,
            child: Scaffold(
                body: SingleChildScrollView(
                    child: Column(children: [
              for (var k = 0; k < rs.length; k++)
                ToolCard(l10n: stringsFor('en'), id: '$k', spec: reg.build(rs[k], ctx), nameOnly: false),
              ToolRowList(rows: rs.sublist(0, 3), registry: reg, ctx: ctx, nameOnly: false),
            ]))),
          ),
        ));
        await t.pumpAndSettle();
        for (var k = 0; k < rs.length; k++) {
          await t.tap(find.byType(ToolCard).at(k));
          await t.pumpAndSettle();
        }
        expect(t.takeException(), isNull);
        await expectLater(find.byType(Scaffold),
            matchesGoldenFile('goldens/cua_${ar ? 'ar' : 'en'}_${w.toInt()}.png'));
      });
    }
  }
  test('routing and summary', () {
    expect(familyOf('${_p}screenshot'), ToolFamily.cua);
    expect(familyOf('mcp__computer-use__type'), ToolFamily.cua);
    final s = cuaSummary(rows()[1], 'en');
    expect(s.appName, 'Safari');
    expect(s.description, 'Click');
    expect(s.tag, 'Save');
    expect(cuaT('ar', 'GroupEvent', {'count': 3}), contains('3'));
    expect(cuaT('en', 'GroupEvent', {'count': 1}), '1 event');
    final g = groupRows(rows());
    expect(g.length, 1);
  });
}
