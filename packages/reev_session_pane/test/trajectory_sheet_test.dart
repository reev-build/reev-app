import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/src/logic/trajectory_model.dart';
import 'package:reev_session_pane/src/widgets/trajectory_sheet.dart';

TrajectoryMessage msg(String role, String text) =>
    TrajectoryMessage(role: role, parts: [TrajectoryTextPart(text)]);

List<TrajectoryRecord> fixture() => [
      TrajectoryRecord(
        requestId: 'r1',
        callSourceKind: 'main',
        modelId: 'z-2-pro',
        startedAt: '2026-01-05T14:03:04',
        durationMs: 1234,
        finishReason: 'toolCalls',
        usage: const TrajectoryUsage(
            inputTokens: 1200, outputTokens: 340, totalTokens: 1540),
        requestMessages: [
          msg('system', 'You are a coding agent.'),
          msg('user', 'Fix the login bug.'),
        ],
        responseMessage: const TrajectoryMessage(role: 'assistant', parts: [
          TrajectoryReasoningPart('The stack trace points at the token store.'),
          TrajectoryToolCallPart(
              toolCallId: 'call_1',
              toolName: 'Read',
              input: {'path': 'lib/auth.dart'}),
        ]),
      ),
      TrajectoryRecord(
        requestId: 'r2',
        callSourceKind: 'main',
        modelId: 'z-2-pro',
        startedAt: '2026-01-05T14:03:19',
        durationMs: 842,
        finishReason: 'stop',
        usage: const TrajectoryUsage(
            inputTokens: 1500, outputTokens: 120, totalTokens: 1620),
        requestMessages: [
          msg('system', 'You are a coding agent.'),
          msg('user', 'Fix the login bug.'),
          msg('assistant', 'Reading the file.'),
          msg('user', 'any progress?'),
        ],
        responseMessage: const TrajectoryMessage(role: 'assistant', parts: [
          TrajectoryTextPart('Patched the token refresh path.'),
          TrajectoryToolResultPart(
              toolCallId: 'call_2', toolName: 'Edit', output: 'ok'),
          TrajectoryImagePart(mediaType: 'image/png'),
        ]),
      ),
      const TrajectoryRecord(
        requestId: 'r3',
        callSourceKind: 'sidecar',
        modelId: 'z-2-flash',
        startedAt: '2026-01-05T14:03:22',
        requestMessages: [
          TrajectoryMessage(
              role: 'user', parts: [TrajectoryTextPart('Title this session')]),
        ],
      ),
    ];

Widget host(Widget child, [Locale locale = const Locale('en')]) => MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ReevTheme.zaiDark(),
      locale: locale,
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: GlobalMaterialLocalizations.delegates,
      home: Scaffold(body: Center(child: child)),
    );

void main() {
  testWidgets('sheet lists calls chronologically with header facts', (t) async {
    await t.pumpWidget(host(SizedBox(
        width: 400, child: ModelTrajectorySheet(records: fixture()))));
    expect(find.text('Model trajectory'), findsOneWidget);
    expect(find.text('Main session'), findsNWidgets(2));
    expect(find.text('Sidecar'), findsOneWidget);
    expect(find.text('z-2-pro'), findsNWidgets(2));
    expect(find.text('14:03:04'), findsOneWidget);
    expect(find.text('1.23s'), findsOneWidget);
    expect(find.text('Tool call · Read'), findsNothing); // detail hidden while closed
    expect(find.textContaining('in 1,200'), findsOneWidget);
    expect(find.textContaining('out 340'), findsOneWidget);
    expect(find.textContaining('3 calls'), findsOneWidget);
  });

  testWidgets('tap reveals input and output detail', (t) async {
    await t.pumpWidget(host(SizedBox(
        width: 400, child: ModelTrajectorySheet(records: fixture()))));
    await t.tap(find.text('z-2-pro').first);
    await t.pump();
    expect(find.text('Input'), findsWidgets);
    expect(find.text('Output'), findsOneWidget);
    expect(find.text('Reasoning'), findsOneWidget);
    expect(find.text('Tool call · Read'), findsOneWidget);
    expect(find.text('ID: call_1'), findsOneWidget);
    expect(find.textContaining('"path": "lib/auth.dart"'), findsOneWidget);
    // tap again folds the card back
    await t.tap(find.text('z-2-pro').first);
    await t.pump();
    expect(find.text('Tool call · Read'), findsNothing);
  });

  testWidgets('delta: second main call shows only the new user message',
      (t) async {
    await t.pumpWidget(host(SizedBox(
        width: 400, child: ModelTrajectorySheet(records: fixture()))));
    await t.tap(find.text('z-2-pro').last);
    await t.pump();
    expect(find.text('any progress?'), findsOneWidget);
    expect(find.text('Fix the login bug.'), findsNothing);
    expect(find.text('Reading the file.'), findsNothing);
    expect(find.text('Patched the token refresh path.'), findsOneWidget);
    expect(find.text('[image · image/png]'), findsOneWidget);
  });

  testWidgets('a call the host cut says so on its card, a whole one does not',
      (t) async {
    final whole = fixture().first;
    await t.pumpWidget(host(SizedBox(
        width: 400, child: ModelTrajectorySheet(records: [whole]))));
    expect(find.byKey(const Key('trajectory-record-truncated')), findsNothing);

    final cut = TrajectoryRecord(
      requestId: whole.requestId,
      modelId: whole.modelId,
      callSourceKind: whole.callSourceKind,
      finishReason: whole.finishReason,
      usage: whole.usage,
      truncated: true,
      requestMessages: whole.requestMessages,
      responseMessage: whole.responseMessage,
    );
    await t.pumpWidget(host(SizedBox(
        width: 400, child: ModelTrajectorySheet(records: [cut]))));
    expect(find.byKey(const Key('trajectory-record-truncated')), findsOneWidget);
    expect(find.text('Cut to fit the size limit'), findsOneWidget);
  });

  testWidgets('plain text filter narrows the list', (t) async {
    await t.pumpWidget(host(SizedBox(
        width: 400, child: ModelTrajectorySheet(records: fixture()))));
    await t.enterText(find.byKey(const Key('trajectory-filter')), 'flash');
    await t.pump();
    expect(find.text('z-2-flash'), findsOneWidget);
    expect(find.text('z-2-pro'), findsNothing);
    await t.enterText(find.byKey(const Key('trajectory-filter')), 'no match');
    await t.pump();
    expect(find.text('No model calls recorded (only Reev Agent writes model-io)'),
        findsOneWidget);
  });

  const sizes = {
    '390x844': Size(390, 844),
    '412x915': Size(412, 915),
    '430x932': Size(430, 932),
  };
  for (final rtl in [false, true]) {
    for (final e in sizes.entries) {
      testWidgets('trajectory sheet golden ${rtl ? "ar" : "en"} dark ${e.key}',
          (t) async {
        t.view.physicalSize = e.value;
        t.view.devicePixelRatio = 1.0;
        addTearDown(t.view.reset);
        await t.pumpWidget(host(
            SizedBox(
                width: e.value.width,
                height: e.value.height,
                child: ModelTrajectorySheet(records: fixture())),
            Locale(rtl ? 'ar' : 'en')));
        await t.pump(const Duration(milliseconds: 200));
        // open the first card so the golden covers the detail rendering
        await t.tap(find.text('z-2-pro').first);
        await t.pump(const Duration(milliseconds: 200));
        await expectLater(
            find.byType(MaterialApp),
            matchesGoldenFile(
                'goldens/trajectory_sheet_${rtl ? "ar" : "en"}_dark_${e.key}.png'));
      });
    }
  }
}
