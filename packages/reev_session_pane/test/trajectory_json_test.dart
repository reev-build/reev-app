import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/src/logic/trajectory_json.dart';
import 'package:reev_session_pane/src/logic/trajectory_model.dart';
import 'package:reev_session_pane/src/widgets/trajectory_sheet.dart';

/// One call as the engine writes it (crates/reev-agent-core/src/trajectory.rs).
Map<String, dynamic> record({
  Object? usage = const {'inputTokens': 10, 'outputTokens': 5, 'totalTokens': 15},
  bool truncated = false,
  List<Map<String, dynamic>>? parts,
}) =>
    {
      'requestId': 'req_1',
      'turnId': 'turn_1',
      'seq': 0,
      'callSourceKind': 'main',
      'modelId': 'z-2-pro',
      'startedAt': '2026-12-07T20:41:38.624Z',
      'durationMs': 12,
      'finishReason': 'toolCalls',
      if (usage != null) 'usage': usage,
      'requestMessages': [
        {
          'role': 'user',
          'parts': parts ?? const [{'type': 'text', 'text': 'اقرأ الملف'}],
        },
      ],
      'responseMessage': {
        'role': 'assistant',
        'parts': const [{'type': 'text', 'text': 'done'}],
      },
      if (truncated) 'truncated': true,
    };

Widget host(Widget child) => MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ReevTheme.zaiDark(),
      home: Scaffold(body: child),
    );

void main() {
  test('maps every part type the engine emits', () {
    final r = trajectoryRecordsFromJson({
      'records': [
        record(parts: const [
          {'type': 'text', 'text': 'hello'},
          {'type': 'reasoning', 'text': 'thinking'},
          {'type': 'toolCall', 'toolCallId': 'c1', 'toolName': 'Read', 'input': {'path': 'a.dart'}},
          {'type': 'toolResult', 'toolCallId': 'c1', 'toolName': 'Read', 'output': 'file body'},
          {'type': 'image', 'mediaType': 'image/png'},
        ]),
      ],
    });
    final parts = r.single.requestMessages.single.parts;
    expect(parts[0], isA<TrajectoryTextPart>());
    expect((parts[1] as TrajectoryReasoningPart).text, 'thinking');
    final call = parts[2] as TrajectoryToolCallPart;
    expect(call.toolName, 'Read');
    expect(call.input, {'path': 'a.dart'});
    expect((parts[3] as TrajectoryToolResultPart).output, 'file body');
    expect((parts[4] as TrajectoryImagePart).mediaType, 'image/png');
  });

  test('an unknown part type becomes a raw part instead of vanishing', () {
    final r = trajectoryRecordsFromJson({
      'records': [
        record(parts: const [
          {'type': 'audioClip', 'bytes': 12, 'label': 'voice'},
        ]),
      ],
    });
    final part = r.single.requestMessages.single.parts.single;
    expect(part, isA<TrajectoryRawPart>(), reason: 'a part the sheet cannot draw still exists');
    expect((part as TrajectoryRawPart).raw, {'type': 'audioClip', 'bytes': 12, 'label': 'voice'});
  });

  test('a record with no usage maps, and carries no invented numbers', () {
    final r = trajectoryRecordsFromJson({'records': [record(usage: null)]});
    expect(r.single.usage, isNull);
    expect(r.single.requestId, 'req_1');
  });

  test('a truncated record keeps its content and carries the host flag', () {
    final cut = trajectoryRecordsFromJson({'records': [record(truncated: true)]}).single;
    expect(cut.requestMessages, isNotEmpty, reason: 'a cut record still shows what it kept');
    // The host cut this call to a cap and said so. The model keeps the fact: a record that dropped
    // it drew as a complete call, which is the one thing this surface must not do.
    expect(cut.truncated, isTrue);
    expect(cut.requestMessages.single.parts.single, isA<TrajectoryTextPart>());
    expect(trajectoryRecordsFromJson({'records': [record()]}).single.truncated, isFalse,
        reason: 'a whole record is not marked');
  });

  test('an empty answer is an empty list, not a crash', () {
    expect(trajectoryRecordsFromJson({'records': []}), isEmpty);
    expect(trajectoryRecordsFromJson(null), isEmpty);
    expect(trajectoryRecordsFromJson({'records': 'nonsense'}), isEmpty);
  });

  testWidgets('a truncated answer says so on the sheet', (t) async {
    await t.pumpWidget(host(ModelTrajectorySheet(
        records: trajectoryRecordsFromJson({'records': [record()]}),
        truncated: true)));
    await t.pump();
    expect(find.byKey(const Key('trajectory-truncated')), findsOneWidget);
    expect(find.textContaining('Some calls are missing from this list'), findsOneWidget);
  });

  testWidgets('an untruncated answer says nothing extra', (t) async {
    await t.pumpWidget(host(ModelTrajectorySheet(
        records: trajectoryRecordsFromJson({'records': [record()]}))));
    await t.pump();
    expect(find.byKey(const Key('trajectory-truncated')), findsNothing);
  });

  testWidgets('the sheet opened with no records says 0 calls', (t) async {
    final records = trajectoryRecordsFromJson({'records': []});
    await t.pumpWidget(host(ModelTrajectorySheet(records: records)));
    await t.pump();
    expect(find.textContaining('0 calls'), findsOneWidget);
  });
}
