import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

/// Row 101: declining is one tap at any question in the reference
/// (ElicitationDialog.tsx:1148-1151 renders a Dismiss button beside the
/// primary on every question; dismiss() at :527-530 responds "decline").
/// Ours only offered Skip on question 1, so declining from question 2 meant
/// walking Back to question 1 first. Reverting the footer makes the second
/// test fail: no Dismiss button exists on question 2.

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

ReevQuestionData _q(String header, String question) => ReevQuestionData(
  header: header,
  question: question,
  options: [
    ReevQuestionOption(id: '$header-1', label: '$header one'),
    ReevQuestionOption(id: '$header-2', label: '$header two'),
  ],
);

void main() {
  testWidgets('dismiss is reachable on the first question', (t) async {
    var dismissed = 0;
    await t.pumpWidget(_app(ReevQuestionPanel(
      questions: [_q('Auth', 'Which sign-in method?')],
      labels: _labels(),
      onSubmit: (_) {},
      onDismiss: () => dismissed++,
    )));

    expect(find.text('Dismiss'), findsOneWidget);
    await t.tap(find.text('Dismiss'));
    await t.pump();
    expect(dismissed, 1);
  });

  testWidgets('dismiss is reachable on a later question, without going back',
      (t) async {
    var dismissed = 0;
    var submitted = 0;
    await t.pumpWidget(_app(ReevQuestionPanel(
      questions: [
        _q('Auth', 'Which sign-in method?'),
        _q('Features', 'What should I include?'),
      ],
      labels: _labels(),
      onSubmit: (_) => submitted++,
      onDismiss: () => dismissed++,
    )));

    await t.tap(find.text('Next'));
    await t.pump();
    expect(find.text('Question 2 of 2'), findsWidgets);

    expect(find.text('Dismiss'), findsOneWidget,
        reason: 'declining must not require walking back to question 1');
    await t.tap(find.text('Dismiss'));
    await t.pump();

    expect(dismissed, 1);
    expect(submitted, 0, reason: 'dismiss declines, it does not submit');
  });

  testWidgets('without a dismiss handler the footer is unchanged', (t) async {
    await t.pumpWidget(_app(ReevQuestionPanel(
      questions: [_q('Auth', 'Which sign-in method?')],
      labels: _labels(),
      onSubmit: (_) {},
      onSkip: () {},
    )));

    expect(find.text('Dismiss'), findsNothing);
    expect(find.text('Skip'), findsOneWidget);
  });
}
