// Row 109: a long question is clamped and can be opened out, on a phone.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';

const long =
    'Which of these platforms need the change, and which ones can wait until '
    'the next release after the migration has settled down?';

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

Widget app(String question, {List<ReevQuestionData>? more}) => MaterialApp(
      theme: ReevTheme.zaiLight(),
      home: Scaffold(
        body: SingleChildScrollView(
          child: ReevQuestionPanel(
            questions: [
              ReevQuestionData(
                  header: 'H',
                  question: question,
                  allowOther: false,
                  options: const [
                    ReevQuestionOption(id: 'a', label: 'First option'),
                  ]),
              ...?more,
            ],
            labels: labels(),
            onSubmit: (_) {},
          ),
        ),
      ),
    );

/// The clamp the user sees: the question's own maxLines.
int? clampOf(WidgetTester t, String question) => t
    .widgetList<BidiText>(find.byType(BidiText))
    .firstWhere((w) => w.text == question)
    .maxLines;

void main() {
  setUpAll(loadReevTestFonts);
  testWidgets('a long question clamps to four lines and opens out on a phone',
      (t) async {
    t.view.physicalSize = const Size(390, 844);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(app(long));
    await t.pump();

    expect(find.text('Expand question'), findsOneWidget);
    expect(clampOf(t, long), 4, reason: 'max-md:line-clamp-4');

    await t.tap(find.text('Expand question'));
    await t.pumpAndSettle();
    expect(clampOf(t, long), isNull, reason: 'opened out shows every line');
    expect(find.text('Collapse question'), findsOneWidget);

    await t.tap(find.text('Collapse question'));
    await t.pumpAndSettle();
    expect(clampOf(t, long), 4);
  });

  testWidgets('a short question gets no toggle and no clamp', (t) async {
    t.view.physicalSize = const Size(390, 844);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(app('Which one?'));
    await t.pump();
    expect(find.text('Expand question'), findsNothing);
    expect(clampOf(t, 'Which one?'), isNull);
  });

  testWidgets('a newline offers the toggle even when the text is short',
      (t) async {
    t.view.physicalSize = const Size(390, 844);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(app('Which one?\nAnd then what?'));
    await t.pump();
    expect(find.text('Expand question'), findsOneWidget);
  });

  testWidgets('above the md breakpoint nothing clamps and no toggle shows',
      (t) async {
    t.view.physicalSize = const Size(1000, 900);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(app(long));
    await t.pump();
    expect(find.text('Expand question'), findsNothing,
        reason: 'the reference clamps only below md');
    expect(clampOf(t, long), isNull);
  });

  testWidgets('moving to the next question collapses it again', (t) async {
    t.view.physicalSize = const Size(390, 844);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(app(long, more: [
      const ReevQuestionData(
          header: 'H2',
          question: 'Second question, also long enough to be clamped by the '
              'panel because it is over eighty characters wide.',
          allowOther: false,
          options: [ReevQuestionOption(id: 'b', label: 'Only')]),
    ]));
    await t.pump();
    await t.tap(find.text('Expand question'));
    await t.pumpAndSettle();
    expect(clampOf(t, long), isNull);
    await t.tap(find.text('Next'));
    await t.pumpAndSettle();
    expect(find.text('Expand question'), findsOneWidget,
        reason: 'the reference resets the expansion on a question change');
  });
}
