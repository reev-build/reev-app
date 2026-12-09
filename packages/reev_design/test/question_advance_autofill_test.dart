import 'package:flutter/services.dart' show LogicalKeyboardKey;
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

/// Row 110: advancing from a question the user navigated but never tapped.
/// The reference fills the focused option into the draft on advance
/// (getDraftsWithAutoSelectedOption, ElicitationDialog.tsx:493-511 @ REEV
/// archive 2026-12-01 (copy c7735821, 26,141 files)), so the answer is real;
/// a question the user never navigated submits nothing, which is the explicit
/// skip, and multi-select is left alone.
ReevQuestionLabels labels() => ReevQuestionLabels(
      stepOf: (c, t) => 'Question $c of $t',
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

const options = [
  ReevQuestionOption(id: 'a', label: 'First option'),
  ReevQuestionOption(id: 'b', label: 'Second option'),
];

Widget app(Widget child) => MaterialApp(
      theme: ReevTheme.zaiLight(),
      home: Scaffold(body: SingleChildScrollView(child: child)),
    );

List<ReevQuestionData> twoQuestions({bool multiSelect = false}) => [
      ReevQuestionData(
        header: 'One',
        question: 'Pick one',
        options: options,
        multiSelect: multiSelect,
        allowOther: false,
      ),
      const ReevQuestionData(
        header: 'Two',
        question: 'Pick another',
        options: options,
        allowOther: false,
      ),
    ];

void main() {
  testWidgets('a focused option is filled in when the user advances',
      (t) async {
    final answers = <List<ReevQuestionAnswer>>[];
    await t.pumpWidget(app(ReevQuestionPanel(
      questions: twoQuestions(),
      labels: labels(),
      onSubmit: answers.add,
    )));
    await t.pumpAndSettle();

    // Navigate to the second row and leave it alone: no Space, no tap.
    // The first arrow lands on the first row; the second walks to the one we
    // want to leave focused but untapped.
    await t.sendKeyEvent(LogicalKeyboardKey.arrowDown);
    await t.pumpAndSettle();
    await t.sendKeyEvent(LogicalKeyboardKey.arrowDown);
    await t.pumpAndSettle();
    expect(FocusManager.instance.primaryFocus?.debugLabel, 'question-row-1');

    await t.sendKeyEvent(LogicalKeyboardKey.enter);
    await t.pumpAndSettle();
    // Answer the second question with a tap, then submit.
    await t.tap(find.text('First option'));
    await t.pumpAndSettle();
    await t.tap(find.text('Submit'));
    await t.pumpAndSettle();

    expect(answers, hasLength(1));
    expect(answers.single[0].selected, ['b']);
    expect(answers.single[1].selected, ['a']);
  });

  testWidgets('a question the user never navigated submits nothing', (t) async {
    final answers = <List<ReevQuestionAnswer>>[];
    await t.pumpWidget(app(ReevQuestionPanel(
      questions: twoQuestions(),
      labels: labels(),
      onSubmit: answers.add,
    )));
    await t.pumpAndSettle();

    await t.tap(find.text('Next'));
    await t.pumpAndSettle();
    await t.tap(find.text('First option'));
    await t.pumpAndSettle();
    await t.tap(find.text('Submit'));
    await t.pumpAndSettle();

    expect(answers, hasLength(1));
    expect(answers.single[0].selected, isEmpty);
  });

  testWidgets('a typed Other answer is not overridden by the focused row',
      (t) async {
    final answers = <List<ReevQuestionAnswer>>[];
    await t.pumpWidget(app(ReevQuestionPanel(
      questions: const [
        ReevQuestionData(
          header: 'One',
          question: 'Pick one',
          options: options,
          allowOther: true,
        ),
      ],
      labels: labels(),
      initialAnswers: const [
        ReevQuestionAnswer(selected: {}, other: 'typed answer'),
      ],
      onSubmit: answers.add,
    )));
    await t.pumpAndSettle();

    // With the Other box holding text the panel does not start on a row, so
    // walk the tab order until an option row has focus, then advance from it.
    for (var i = 0; i < 8; i++) {
      final label = FocusManager.instance.primaryFocus?.debugLabel ?? '';
      if (label.startsWith('question-row-')) break;
      await t.sendKeyEvent(LogicalKeyboardKey.tab);
      await t.pumpAndSettle();
    }
    // Tab only moves the focus; the cursor the guard reads moves with the
    // arrows: the first press lands it on the first row, the second on the
    // second.
    await t.sendKeyEvent(LogicalKeyboardKey.arrowDown);
    await t.pumpAndSettle();
    await t.sendKeyEvent(LogicalKeyboardKey.arrowDown);
    await t.pumpAndSettle();
    expect(FocusManager.instance.primaryFocus?.debugLabel, 'question-row-1');
    await t.sendKeyEvent(LogicalKeyboardKey.enter);
    await t.pumpAndSettle();

    // The typed answer stands alone: no option is added on top of it.
    expect(answers.single.single.selected, isEmpty);
    expect(answers.single.single.other, 'typed answer');
  });

  testWidgets('multi-select is left alone by the focused-row fill',
      (t) async {
    final answers = <List<ReevQuestionAnswer>>[];
    await t.pumpWidget(app(ReevQuestionPanel(
      questions: const [
        ReevQuestionData(
          header: 'One',
          question: 'Pick any',
          options: options,
          multiSelect: true,
          allowOther: false,
        ),
      ],
      labels: labels(),
      onSubmit: answers.add,
    )));
    await t.pumpAndSettle();

    // Focus the second row and submit without toggling it: multi-select has no
    // focused-row fill, so the answer stays empty.
    await t.sendKeyEvent(LogicalKeyboardKey.arrowDown);
    await t.pumpAndSettle();
    await t.sendKeyEvent(LogicalKeyboardKey.arrowDown);
    await t.pumpAndSettle();
    expect(FocusManager.instance.primaryFocus?.debugLabel, 'question-row-1');
    await t.sendKeyEvent(LogicalKeyboardKey.enter);
    await t.pumpAndSettle();

    expect(answers, hasLength(1));
    expect(answers.single.single.selected, isEmpty);
  });
}
