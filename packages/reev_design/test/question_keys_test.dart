import 'package:flutter/services.dart' show LogicalKeyboardKey;
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

/// Row 108: the questionnaire from a keyboard. The reference keeps an active
/// row, moves real focus to it with optionRefs.current[i].focus()
/// (ElicitationDialog.tsx:408-419 @82a618d4), starts with nothing active so
/// focus never reads as a choice (:490-492), answers the active row on Space,
/// advances or submits on Enter, and goes back on Escape, dismissing on the
/// first question (:608-660).
///
/// Two witnesses per fact: the focus itself, read from the tree, and what the
/// user sees - the chosen card's indicator, and a golden of the row under the
/// cursor.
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

const twoOptions = [
  ReevQuestionOption(id: 'a', label: 'First option'),
  ReevQuestionOption(id: 'b', label: 'Second option'),
];

Widget app(Widget child) => MaterialApp(
      theme: ReevTheme.zaiLight(),
      home: Scaffold(body: SingleChildScrollView(child: child)),
    );

String? focusedRow() => FocusManager.instance.primaryFocus?.debugLabel;

/// What the user sees on the row: the chosen single-select card carries the
/// filled indicator, an unchosen one does not.
bool chosen(WidgetTester t, String label) {
  final card =
      find.ancestor(of: find.text(label), matching: find.byType(InkWell));
  return find
      .descendant(of: card, matching: find.byIcon(Icons.circle))
      .evaluate()
      .isNotEmpty;
}

void main() {
  cursorTests();
  testWidgets('nothing is focused at rest, arrows move focus, Space answers '
      'the row it is on, Enter submits', (t) async {
    final answers = <List<ReevQuestionAnswer>>[];
    await t.pumpWidget(app(ReevQuestionPanel(
      questions: const [
        ReevQuestionData(
            header: 'H', question: 'Which one?', allowOther: false,
            options: twoOptions),
      ],
      labels: labels(),
      onSubmit: answers.add,
    )));
    await t.pump();
    expect(focusedRow(), isNot('question-row-0'),
        reason: 'at rest focus is on the panel, so no row reads as chosen');

    await t.sendKeyEvent(LogicalKeyboardKey.arrowDown);
    await t.pumpAndSettle();
    expect(focusedRow(), 'question-row-0',
        reason: 'the first arrow lands on the first row');

    await t.sendKeyEvent(LogicalKeyboardKey.arrowDown);
    await t.pumpAndSettle();
    expect(focusedRow(), 'question-row-1', reason: 'and moves down');

    await t.sendKeyEvent(LogicalKeyboardKey.space);
    await t.pumpAndSettle();
    expect(chosen(t, 'Second option'), isTrue,
        reason: 'Space answers the row the cursor is on');
    expect(chosen(t, 'First option'), isFalse);

    await t.sendKeyEvent(LogicalKeyboardKey.enter);
    await t.pumpAndSettle();
    expect(answers, hasLength(1), reason: 'Enter submits the last question');
    expect(answers.single.single.selected, {'b'});
  });

  testWidgets('the row under the cursor is drawn with the ring', (t) async {
    await t.pumpWidget(app(ReevQuestionPanel(
      questions: const [
        ReevQuestionData(
            header: 'H', question: 'Which one?', allowOther: false,
            options: twoOptions),
      ],
      labels: labels(),
      onSubmit: (_) {},
    )));
    await t.pump();
    await t.sendKeyEvent(LogicalKeyboardKey.arrowDown);
    await t.pumpAndSettle();
    await t.sendKeyEvent(LogicalKeyboardKey.arrowDown);
    await t.pumpAndSettle();
    expect(focusedRow(), 'question-row-1', reason: 'the frame we capture');
    await expectLater(find.byType(ReevQuestionPanel),
        matchesGoldenFile('goldens/question_keys_cursor.png'));
  });

  testWidgets('Escape goes back a question, and dismisses on the first',
      (t) async {
    var dismissed = 0;
    await t.pumpWidget(app(ReevQuestionPanel(
      questions: const [
        ReevQuestionData(
            header: 'H', question: 'First question?', allowOther: false,
            options: twoOptions),
        ReevQuestionData(
            header: 'H', question: 'Second question?', allowOther: false,
            options: twoOptions),
      ],
      labels: labels(),
      onSubmit: (_) {},
      onDismiss: () => dismissed++,
    )));
    await t.pump();
    await t.sendKeyEvent(LogicalKeyboardKey.enter);
    await t.pumpAndSettle();
    expect(find.text('Second question?'), findsOneWidget);

    await t.sendKeyEvent(LogicalKeyboardKey.escape);
    await t.pumpAndSettle();
    expect(find.text('First question?'), findsOneWidget,
        reason: 'Escape steps back, it does not leave');
    expect(dismissed, 0);

    await t.sendKeyEvent(LogicalKeyboardKey.escape);
    await t.pumpAndSettle();
    expect(dismissed, 1, reason: 'on the first question Escape declines');
  });
}

/// The ring the user sees on a row is the card's own border: 2px brand when the
/// cursor is on it, 1.5px when it is merely chosen, 1px otherwise (row 108).
double? ringWidth(WidgetTester t, String label) {
  final m = t.widget<Material>(
      find.ancestor(of: find.text(label), matching: find.byType(Material)).first);
  final shape = m.shape;
  if (shape is! RoundedRectangleBorder) return null;
  return shape.side.width;
}

Widget twoQuestions() => app(ReevQuestionPanel(
      questions: const [
        ReevQuestionData(
            header: 'H1',
            question: 'First?',
            allowOther: false,
            options: twoOptions),
        ReevQuestionData(
            header: 'H2',
            question: 'Second?',
            allowOther: false,
            options: twoOptions),
      ],
      labels: labels(),
      onSubmit: (_) {},
    ));

void cursorTests() {
  testWidgets('advancing to a question with no answer leaves no row ringed',
      (t) async {
    await t.pumpWidget(twoQuestions());
    await t.pump();
    await t.sendKeyEvent(LogicalKeyboardKey.arrowDown);
    await t.pumpAndSettle();
    await t.sendKeyEvent(LogicalKeyboardKey.space);
    await t.pumpAndSettle();
    await t.sendKeyEvent(LogicalKeyboardKey.enter); // Next
    await t.pumpAndSettle();
    expect(ringWidth(t, 'First option'), 1.0,
        reason: 'the new question has no answer, so nothing carries the ring');
    expect(focusedRow(), isNot('question-row-0'));
  });

  testWidgets('going back rings the row the earlier question was answered on',
      (t) async {
    await t.pumpWidget(twoQuestions());
    await t.pump();
    await t.sendKeyEvent(LogicalKeyboardKey.arrowDown);
    await t.pumpAndSettle();
    await t.sendKeyEvent(LogicalKeyboardKey.arrowDown);
    await t.pumpAndSettle();
    await t.sendKeyEvent(LogicalKeyboardKey.space);
    await t.pumpAndSettle();
    await t.sendKeyEvent(LogicalKeyboardKey.enter);
    await t.pumpAndSettle();
    await t.sendKeyEvent(LogicalKeyboardKey.escape);
    await t.pumpAndSettle();
    expect(ringWidth(t, 'Second option'), 2.0,
        reason: 'back on question one, the cursor sits on the answered row');
    expect(ringWidth(t, 'First option'), 1.0);
  });
}
