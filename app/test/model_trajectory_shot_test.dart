// The model trajectory sheet, rendered from records a real engine turn produced.
//
// The records are not authored here. app/test/fixtures/trajectory_turn.json is the verbatim answer
// of `session/trajectory` - the read command the app calls - dumped by a harness that ran one turn
// through reev-agent-core's own Engine (session/create, session/send, then the read) and copied
// over untouched. The model client and the tool runtime are the crate's scripted test fakes: there
// is no provider and no device in this sandbox, so the content is scripted while the capture path,
// the record shape and the read are the shipped host code. No line of the file was written by hand.
//
// This test maps that JSON through the production mapper, pushes the production sheet the way the
// app pushes it, and writes two PNGs: the turn as recorded, and the same turn with the flag a
// ceiling-hit answer carries.
import 'dart:convert';
import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_session_pane/src/logic/trajectory_json.dart';
import 'package:reev_session_pane/src/logic/trajectory_model.dart';
import 'package:reev_session_pane/src/widgets/trajectory_sheet.dart';

Future<void> _shoot(WidgetTester t, String name) async {
  await t.runAsync(() async {
    final b = t.renderObject<RenderRepaintBoundary>(find.byKey(const Key('shot')));
    final img = await b.toImage(pixelRatio: 3);
    debugPrint('SHOT-DIMS $name boundary=${b.size} image=${img.width}x${img.height}');
    final bytes = await img.toByteData(format: ui.ImageByteFormat.png);
    Directory('/tmp/shot').createSync(recursive: true);
    File('/tmp/shot/$name.png').writeAsBytesSync(bytes!.buffer.asUint8List());
  });
}

Widget _host(void Function(BuildContext) open) => RepaintBoundary(
      key: const Key('shot'),
      child: MaterialApp(
        debugShowCheckedModeBanner: false,
        theme: ReevTheme.zaiDark(),
        locale: const Locale('en'),
        supportedLocales: const [Locale('en'), Locale('ar')],
        localizationsDelegates: GlobalMaterialLocalizations.delegates,
        home: Builder(
          builder: (ctx) => Scaffold(
            body: Center(
              child: TextButton(
                onPressed: () => open(ctx),
                child: const Text('open'),
              ),
            ),
          ),
        ),
      ),
    );

// Two testWidgets in this file that each push a modal and capture deadlock the tester at teardown:
// each passes alone, together they hang and flutter_tools never exits (it is not a timeout - the
// second test never even starts). Both captures therefore live in one test, with the tree reset
// between them, which is also why the second pumpWidget(const SizedBox()) below is load-bearing.
void main() {
  testWidgets('the trajectory sheet renders a real turn', (t) async {
    await loadReevTestFonts();
    t.view.physicalSize = const Size(1170, 2532);
    t.view.devicePixelRatio = 3;

    final raw = File('test/fixtures/trajectory_turn.json').readAsStringSync();
    final records = trajectoryRecordsFromJson(jsonDecode(raw));
    expect(records, hasLength(2), reason: 'the read command answered this turn with two calls');
    // Every field the sheet draws has to come through the mapper from the host's own names, not
    // from a record built in this file. These are the read command's values, not the mapper's.
    final first = records.first;
    expect(first.requestId, startsWith('req'));
    expect(first.modelId, 'glm-5.1');
    expect(first.callSourceKind, 'main');
    expect(first.startedAt, endsWith('Z'));
    expect(first.finishReason, 'toolCalls');
    expect(first.usage?.inputTokens, 12480);
    expect(first.usage?.outputTokens, 320);
    expect(first.usage?.totalTokens, 12800);
    expect([for (final m in first.requestMessages) m.role], ['system', 'user']);
    final call = first.responseMessage!.parts.whereType<TrajectoryToolCallPart>().single;
    expect(call.toolName, 'echo');
    expect(call.toolCallId, 'call_1');
    expect((call.input as Map)['path'], '/w/lib/sidebar/sidebar.dart');
    final second = records[1];
    expect([for (final m in second.requestMessages) m.role],
        ['system', 'user', 'assistant', 'tool']);
    final result = second.requestMessages.last.parts
        .whereType<TrajectoryToolResultPart>()
        .single;
    expect(result.toolCallId, 'call_1');
    expect(result.output, isNotEmpty);
    expect(second.responseMessage!.parts.whereType<TrajectoryTextPart>().single.text,
        contains('الشريط الجانبي'));
    // And the summary line reads the same numbers the host reported.
    final summary = summarizeTrajectoryRecords(records);
    expect(summary.totalTokens, 12800 + 13056);
    expect(summary.models, ['glm-5.1']);
    debugPrint('SHOT records=${records.length}');

    // 1. The turn as it was recorded, first call opened: the request that went out, the reasoning,
    // and the tool call with its arguments.
    await t.pumpWidget(_host((ctx) => ModelTrajectorySheet.show(ctx, records: records)));
    await t.tap(find.text('open'));
    await t.pump(const Duration(milliseconds: 400));
    await t.pump(const Duration(milliseconds: 400));
    await t.tap(find.text('Main session').first);
    await t.pump(const Duration(milliseconds: 300));
    debugPrint('SHOT-DETAIL toolcall=${find.textContaining('echo').evaluate().length} '
        'reasoning=${find.textContaining('أفكر').evaluate().length}');
    debugPrint('EXC ${t.takeException()}');
    await _shoot(t, 'model_trajectory_en');

    // Drop the first tree (and its open route) before the second, or the tap lands on the old
    // sheet's barrier instead of the new button.
    await t.pumpWidget(const SizedBox());
    await t.pump();

    // 2. The same records with the flag a ceiling-hit answer carries: the sheet must say the turn
    // had more calls than are shown, or a reader believes the list is the whole turn.
    await t.pumpWidget(_host((ctx) =>
        ModelTrajectorySheet.show(ctx, records: records, truncated: true)));
    await t.tap(find.text('open'));
    await t.pump(const Duration(milliseconds: 400));
    await t.pump(const Duration(milliseconds: 400));
    debugPrint('SHOT-TRUNC line=${find.byKey(const Key('trajectory-truncated')).evaluate().length}');
    debugPrint('EXC ${t.takeException()}');
    await _shoot(t, 'model_trajectory_truncated_en');

    await t.pumpWidget(const SizedBox());
  });
}
