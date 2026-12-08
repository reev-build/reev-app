import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

/// Row 102: an AskUserQuestion the engine will answer itself carries a deadline
/// (`pendingInteraction.autoResolution`). The reference shows the seconds left
/// inside the window that deadline declares (ElicitationDialog.tsx:53-71,
/// :943-961); ours showed nothing, so a question that would answer itself in
/// forty seconds looked like one that had blocked the run.

const _countdown = Key('question-countdown');

QuestionPrompt _prompt({QuestionAutoResolution? auto}) => QuestionPrompt(
      'q1',
      autoResolution: auto,
      items: const [
        QuestionItem('q0', 'Which database should I use?', options: [
          QuestionOption('pg', 'Postgres'),
          QuestionOption('lite', 'SQLite'),
        ]),
      ],
    );

Widget _host(QuestionPrompt prompt, {required int Function() nowMs}) =>
    MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ReevTheme.zaiLight(),
      home: Scaffold(
        body: Align(
          alignment: Alignment.bottomCenter,
          child: QuestionDock(
            prompt: prompt,
            nowMs: nowMs,
            onAnswer: (_) async {},
            onDismiss: () async {},
          ),
        ),
      ),
    );

void main() {
  testWidgets('a question with no deadline draws no countdown', (tester) async {
    await tester.pumpWidget(_host(_prompt(), nowMs: () => 0));
    await tester.pump();

    expect(find.byKey(_countdown), findsNothing);
  });

  testWidgets('before the window opens the countdown is not drawn',
      (tester) async {
    // Visible from 5 minutes after the ask, answerable at 6.
    await tester.pumpWidget(_host(
      _prompt(
          auto: const QuestionAutoResolution(
              visibleAtMs: 300000, deadlineAtMs: 360000)),
      nowMs: () => 100000,
    ));
    await tester.pump();

    expect(find.byKey(_countdown), findsNothing);
  });

  testWidgets('inside the window it counts the seconds down', (tester) async {
    var now = 300000;
    await tester.pumpWidget(_host(
      _prompt(
          auto: const QuestionAutoResolution(
              visibleAtMs: 300000, deadlineAtMs: 342000)),
      nowMs: () => now,
    ));
    await tester.pump();

    expect(find.byKey(_countdown), findsOneWidget);
    expect(find.text('42s'), findsOneWidget);

    now += 1000;
    await tester.pump(const Duration(seconds: 1));
    expect(find.text('41s'), findsOneWidget);

    // At the deadline the engine answers, so the chip goes away rather than
    // sitting at zero.
    now = 342000;
    await tester.pump(const Duration(seconds: 1));
    expect(find.byKey(_countdown), findsNothing);

    await tester.pumpWidget(const SizedBox());
  });

  testWidgets('a snoozed deadline draws nothing', (tester) async {
    // The user has touched the prompt: the countdown is stopped on purpose
    // (reference: `state: "snoozed"`, ElicitationDialog.tsx:56-58).
    await tester.pumpWidget(_host(
      _prompt(
          auto: const QuestionAutoResolution(
              visibleAtMs: 0, deadlineAtMs: 60000, snoozed: true)),
      nowMs: () => 30000,
    ));
    await tester.pump();

    expect(find.byKey(_countdown), findsNothing);
  });

  testWidgets('the last second reads 1s, never 0s', (tester) async {
    await tester.pumpWidget(_host(
      _prompt(
          auto: const QuestionAutoResolution(
              visibleAtMs: 0, deadlineAtMs: 1000)),
      nowMs: () => 999,
    ));
    await tester.pump();

    expect(find.text('1s'), findsOneWidget);

    await tester.pumpWidget(const SizedBox());
  });
}
