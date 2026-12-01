import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';
import 'test_fonts.dart';

final reg = ToolRendererRegistry();
const ctx = ToolContext(workspacePath: '/ws');
ToolContext arCtx() =>
    const ToolContext(workspacePath: '/ws', l10n: ToolStrings('ar'));

const pixel =
    'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==';

ToolCallRow cuaRow(String action,
        {String status = 'success',
        Map<String, Object?> input = const {},
        String? outputText,
        Map<String, Object?>? display,
        String? toolName}) =>
    ToolCallRow.fromJson({
      'toolCallId': 'c1',
      'toolName': toolName ?? 'mcp__computer_use__$action',
      'status': status,
      'input': input,
      'output': {
        'text': outputText ?? '',
        if (display != null) 'display': display,
      },
    });

void main() {
  setUpAll(loadTestFonts);

  test('tool name parsing: feat + plugin namespace, non-cua rejected', () {
    expect(readCuaToolName('mcp__computer_use__left_click'), 'left_click');
    expect(readCuaToolName('mcp__plugin_zcode_cua_computer_use__type'), 'type');
    expect(readCuaToolName('mcp__fs__read'), isNull);
    expect(readCuaToolName('Bash'), isNull);
  });

  test('click summary: element name resolved from the returned listing', () {
    final spec = reg.build(
        cuaRow('left_click',
            input: {
              'app': {'bundle_id': 'com.apple.finder'},
              'target': {'type': 'element', 'index': 57},
            },
            outputText:
                'app: com.apple.finder pid=410 "Finder"\n[12] button "Back"\n[57] textarea "Notes" = Untitled document\n[58] button "Save"'),
        ctx);
    expect(spec.kindLabel, 'Finder');
    expect(spec.primaryText, 'Click');
    expect(spec.kindDetail, '"Notes"');
    expect(spec.showFailureStatus, false);
    expect(spec.bodyKind, BodyKind.cuaDetails);
    final v = spec.bodyData.first as CuaDetailsView;
    expect(v.resultText, 'Action completed');
    expect(v.actionRows.map((r) => r.label), contains('Target'));
  });

  test('numeric element name becomes a localized element tag', () {
    final spec = reg.build(
        cuaRow('left_click',
            input: {'target': {'type': 'element', 'index': 57}},
            outputText: '[57] 57'),
        ctx);
    expect(spec.kindLabel, 'Computer Use');
    expect(spec.kindDetail, 'Element #57');
  });

  test('key summary: shortcut formatted with mac symbols', () {
    final spec = reg.build(
        cuaRow('key', input: {'key': 'cmd+shift+p'}), ctx);
    expect(spec.primaryText, 'Press');
    expect(spec.kindDetail, '⌘⇧P');
  });

  test('type summary and typed-count result', () {
    final spec = reg.build(
        cuaRow('type', input: {'text': 'hello world'}, outputText: 'ok'), ctx);
    final v = spec.bodyData.first as CuaDetailsView;
    expect(v.resultText, 'Typed 11 characters');
  });

  test('wait result', () {
    final spec = reg.build(cuaRow('wait', input: {'duration': 3}), ctx);
    final v = spec.bodyData.first as CuaDetailsView;
    expect(v.resultText, 'Waited 3 seconds');
    expect(v.actionRows.last.value, '3 seconds');
  });

  test('failed display: failure word, reason and suggested action', () {
    final spec = reg.build(
        cuaRow('left_click',
            input: {'target': {'type': 'element', 'index': 3}},
            display: {
              'kind': 'cua',
              'status': 'failed',
              'errorCode': 'element_stale',
              'text': 'stale',
            }),
        ctx);
    expect(spec.showFailureStatus, true);
    final v = spec.bodyData.first as CuaDetailsView;
    expect(v.success, false);
    expect(v.resultText, 'Element is stale');
    expect(v.failureReason, contains('no longer available'));
    expect(v.suggestedAction, contains('Read the app interface again'));
  });

  test('request_access: permission rows and readiness', () {
    final spec = reg.build(
        cuaRow('request_access',
            outputText:
                '{"accessibility": {"status_after": "granted"}, "screen_recording": {"status_after": "denied"}, "platform": "macos", "backend": "helper", "authorization_subject": {"display_name": "Reev Helper"}}'),
        ctx);
    final v = spec.bodyData.first as CuaDetailsView;
    expect(v.success, false);
    expect(v.resultText, 'Computer Use permissions are incomplete');
    expect(v.permissionRows[0].status, true);
    expect(v.permissionRows[1].status, false);
    expect(v.environmentRows.map((r) => r.value),
        containsAll(['macOS', 'helper', 'Reev Helper']));
  });

  test('list_apps: sorted active-first with count result', () {
    final spec = reg.build(
        cuaRow('list_apps',
            outputText:
                '[{"name": "Notes", "bundle_id": "com.apple.Notes"}, {"name": "Finder", "bundle_id": "com.apple.finder", "active": true}]'),
        ctx);
    final v = spec.bodyData.first as CuaDetailsView;
    expect(v.resultText, 'Found 2 running apps');
    expect(v.apps!.first.name, 'Finder');
  });

  test('list_windows summary counts windows', () {
    final spec = reg.build(
        cuaRow('list_windows',
            input: {'app': {'bundle_id': 'com.apple.finder'}},
            outputText:
                '[{"title": "Downloads", "bounds": [0, 0, 800, 600], "main": true, "focused": true}, {"title": null, "bounds": [0, 0, 400, 300]}]'),
        ctx);
    expect(spec.kindLabel, 'Computer Use'); // summary falls back; details name the app
    expect(spec.primaryText, '2 windows');
    final v = spec.bodyData.first as CuaDetailsView;
    expect(v.windows!.length, 2);
    expect(v.windows!.first.main, true);
    expect(v.actionRows.firstWhere((r) => r.label == 'App').value, 'Finder');
  });

  test('screenshot: metadata + embedded image; unavailable placeholder otherwise', () {
    final withImg = reg.build(
        cuaRow('screenshot',
            outputText: 'Full-screen screenshot 1440x900px\n[Attached image/png: shot]',
            display: {
              'kind': 'cua',
              'status': 'ok',
              'structuredContent': '{"result": "{}", "image": {"mime_type": "image/png", "data": "${pixel.substring(pixel.indexOf(',') + 1)}"}}',
            }),
        ctx);
    final sv = (withImg.bodyData.first as CuaDetailsView).screenshot!;
    expect(sv.width, 1440);
    expect(sv.height, 900);
    expect(sv.fullScreen, true);
    expect(sv.mimeType, 'image/png');
    expect(sv.dataUrl, startsWith('data:image/png;base64,'));
    final noImg = reg.build(cuaRow('screenshot', outputText: 'screenshot 800x600px'), ctx);
    expect((noImg.bodyData.first as CuaDetailsView).screenshot!.dataUrl, isNull);
  });

  test('error marker JSON: failed with target app row', () {
    final spec = reg.build(
        cuaRow('left_click',
            input: {'target': {'type': 'element', 'index': 9}},
            outputText:
                'Error executing tool: {"error": "element_not_found", "state_id": "st-12", "target_app": {"name": "Notes", "bundle_id": "com.apple.Notes"}}'),
        ctx);
    expect(spec.kindLabel, 'Computer Use');
    final v = spec.bodyData.first as CuaDetailsView;
    expect(v.actionRows.firstWhere((r) => r.label == 'App').value, 'Notes');
    expect(v.success, false);
    expect(v.resultText, 'Action failed');
    expect(v.stateRows.any((r) => r.value == 'st-12'), true);
  });

  testWidgets('cua details golden en/ar', (t) async {
    for (final ar in [false, true]) {
      await t.binding.setSurfaceSize(const Size(390, 430));
      addTearDown(() => t.binding.setSurfaceSize(null));
      final spec = reg.build(
          cuaRow('left_click',
              input: {
                'app': {'bundle_id': 'com.apple.finder'},
                'target': {'type': 'element', 'index': 57},
              },
              outputText:
                  '{"state_id": "st-42", "app": {"bundle_id": "com.apple.finder", "name": "Finder"}, "window": {"title": "Downloads"}, "focused_element": 57, "changes": {"added_count": 2, "removed_count": 1}}'),
          ar ? arCtx() : ctx);
      await t.pumpWidget(MaterialApp(
          debugShowCheckedModeBanner: false,
          theme: ReevTheme.zaiDark(),
          home: Directionality(
              textDirection: ar ? TextDirection.rtl : TextDirection.ltr,
              child: Scaffold(
                  body: Padding(
                      padding: const EdgeInsets.all(12),
                      child: ToolCardBody(spec: spec))))));
      await expectLater(find.byType(Scaffold),
          matchesGoldenFile('goldens/cua_details_390_${ar ? 'ar' : 'en'}.png'));
    }
  });
}
