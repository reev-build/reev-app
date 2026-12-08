import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

/// Row 100: AskUserQuestion is optional clarification, not a required form.
/// The reference submits partial or empty answers and lets the agent continue
/// (ElicitationDialog.tsx:276-286, submitWithDrafts :453), so the primary
/// button must never disable on a missing selection. Reverting the change
/// makes the first two tests fail: the button comes back disabled, the tap
/// does nothing, and the panel never advances.

Widget _app(Widget body) => MaterialApp(
  theme: ReevTheme.zaiDark(),
  debugShowCheckedModeBanner: false,
  home: Scaffold(
    body: SingleChildScrollView(padding: const EdgeInsets.all(12), child: body),
  ),
);

ReevQuestionLabels _labels() => ReevQuestionLabels(
  stepOf: (a, b) => 'Question $a of $b',
  next: 'Next',
  back: 'Back',
  submit: 'Submit',
  skip: 'Skip',
  dismiss: 'Dismiss',
  otherLabel: 'Other...',
  otherHint: 'Type your answer...',
  multiHint: 'Select all that apply',
  recommended: 'Recommended',
  expandQuestion: 'Expand question',
  collapseQuestion: 'Collapse question',
);

ReevQuestionData _q(String header, String question, List<String> ids) =>
    ReevQuestionData(
      header: header,
      question: question,
      options: [
        for (final id in ids) ReevQuestionOption(id: id, label: id),
      ],
    );

void main() {
  testWidgets('submit with nothing chosen still answers', (t) async {
    List<ReevQuestionAnswer>? out;
    await t.pumpWidget(_app(ReevQuestionPanel(
      questions: [_q('Auth', 'Which sign-in method?', ['JWT', 'Sessions'])],
      labels: _labels(),
      onSubmit: (a) => out = a,
    )));

    expect(find.text('Submit'), findsOneWidget);
    await t.tap(find.text('Submit'));
    await t.pump();

    expect(out, isNotNull,
        reason: 'Submit must not be a dead button on a blank question');
    expect(out!.single.isEmpty, isTrue,
        reason: 'a blank answer is submitted as blank, not invented');
  });

  testWidgets('next with nothing chosen moves to the following question',
      (t) async {
    List<ReevQuestionAnswer>? out;
    await t.pumpWidget(_app(ReevQuestionPanel(
      questions: [
        _q('Auth', 'Which sign-in method?', ['JWT', 'Sessions']),
        _q('Features', 'What should I include?', ['Tests', 'Docs']),
      ],
      labels: _labels(),
      onSubmit: (a) => out = a,
    )));

    expect(find.text('Question 1 of 2'), findsWidgets);
    await t.tap(find.text('Next'));
    await t.pump();

    expect(find.text('Question 2 of 2'), findsWidgets,
        reason: 'Next is navigation, not validation');
    expect(out, isNull);
  });

  testWidgets('a partial answer set keeps only the answered question',
      (t) async {
    List<ReevQuestionAnswer>? out;
    await t.pumpWidget(_app(ReevQuestionPanel(
      questions: [
        _q('Auth', 'Which sign-in method?', ['JWT', 'Sessions']),
        _q('Features', 'What should I include?', ['Tests', 'Docs']),
      ],
      labels: _labels(),
      onSubmit: (a) => out = a,
    )));

    await t.tap(find.text('JWT'));
    await t.pump();
    await t.tap(find.text('Next'));
    await t.pump();
    // Second question left blank on purpose.
    await t.tap(find.text('Submit'));
    await t.pump();

    expect(out, isNotNull);
    expect(out!.length, 2);
    expect(out![0].selected, ['JWT']);
    expect(out![1].isEmpty, isTrue);
  });
}
