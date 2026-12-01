import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';
import 'test_fonts.dart';

ToolCallRow row(Map<String, Object?> m) => ToolCallRow.fromJson({
      'toolCallId': 'm1',
      'toolName': 'mcp__plugin:acme:firebase__firebase_get_environment',
      'input': {'project': 'demo', 'verbose': true},
      ...m,
    });

Widget host(Widget child, {bool ar = false, double w = 390}) => MaterialApp(
    debugShowCheckedModeBanner: false,
    theme: ReevTheme.zaiDark(),
    home: Directionality(
        textDirection: ar ? TextDirection.rtl : TextDirection.ltr,
        child: Scaffold(
            body: Padding(
                padding: const EdgeInsets.all(12),
                child: SizedBox(width: w, child: SingleChildScrollView(child: child))))));

void main() {
  setUpAll(loadTestFonts);
  final reg = ToolRendererRegistry();
  const ctx = ToolContext(workspacePath: '/ws');

  Map<String, Object?> ok(String text) => {
        'status': 'success',
        'output': {
          'text': text,
          'display': {
            'kind': 'mcp_tool',
            'serverName': 'plugin:acme:firebase',
            'toolName': 'firebase_get_environment',
            'description': 'Returns the active Firebase environment.'
          }
        }
      };

  test('labels: plugin server last segment, repeated prefix removed', () {
    final s = reg.build(row(ok('x')), ctx);
    expect(s.kindDetail, 'Firebase');
    expect(s.primaryText, 'Get environment');
    expect(formatMcpServerLabel('plugin:acme:my_srv'), 'My srv');
    expect(s.separator, isTrue);
  });

  test('pending and cancelled are summary-only', () {
    expect(reg.build(row({'status': 'pendingApproval'}), ctx).hasBody, isFalse);
    expect(reg.build(row({'status': 'cancelled'}), ctx).hasBody, isFalse);
    expect(reg.build(row(ok('x')), ctx).hasBody, isTrue);
  });

  testWidgets('compact result, then call details toggles', (t) async {
    final spec = reg.build(row(ok('Production')), ctx);
    await t.pumpWidget(host(McpBody(spec: spec, l: const ToolStrings('en'))));
    expect(find.text('Production'), findsOneWidget);
    expect(find.text('Returns the active Firebase environment.'), findsNothing);
    await t.tap(find.text('View call details'));
    await t.pump();
    expect(find.text('Returns the active Firebase environment.'), findsOneWidget);
    expect(find.text('Parameters'), findsOneWidget);
    expect(find.textContaining('"project": "demo"'), findsOneWidget);
    expect(find.byType(BackdropFilter), findsNothing);
  });

  testWidgets('error shows destructive Result block', (t) async {
    final spec = reg.build(
        row({
          'status': 'error',
          'error': {'code': 'E', 'message': 'quota exceeded'}
        }),
        ctx);
    await t.pumpWidget(host(McpBody(spec: spec, l: const ToolStrings('en'))));
    expect(find.text('quota exceeded'), findsOneWidget);
    expect(find.text('Result'), findsOneWidget);
  });

  for (final ar in [false, true])
  for (final gw in [390.0, 412.0, 430.0]) {
    testWidgets('golden ${ar ? 'ar' : 'en'} $gw', (t) async {
      await t.binding.setSurfaceSize(Size(gw, 560));
      addTearDown(() => t.binding.setSurfaceSize(null));
      final spec = reg.build(
          row(ok('{"project":"demo","env":"production","regions":["us-central1","europe-west1"],"quota":{"used":12,"limit":100}}')),
          ToolContext(workspacePath: '/ws', l10n: ToolStrings(ar ? 'ar' : 'en')));
      await t.pumpWidget(host(McpBody(spec: spec, l: ToolStrings(ar ? 'ar' : 'en')), ar: ar));
      await t.tap(find.text(ar ? 'عرض تفاصيل الاستدعاء' : 'View call details'));
      await t.pumpAndSettle();
      await expectLater(find.byType(Scaffold), matchesGoldenFile('goldens/mcp_${gw.toInt()}_${ar ? 'ar' : 'en'}.png'));
    });
  }
}
