import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

Widget _host(Widget child, {double scale = 1.0, bool dark = false}) {
  return MediaQuery(
    data: MediaQueryData(
      size: const Size(390, 844),
      disableAnimations: true,
      textScaler: TextScaler.linear(scale),
    ),
    child: MaterialApp(
      theme: dark ? ReevTheme.zaiDark() : ReevTheme.zaiLight(),
      home: Directionality(
        textDirection: TextDirection.ltr,
        child: Scaffold(body: SafeArea(child: child)),
      ),
    ),
  );
}

String _stepOf(int c, int t) => 'Question $c of $t';

void main() {
  testWidgets('light theme: usage bars and current turn dot read clearly', (
    t,
  ) async {
    t.view.physicalSize = const Size(390, 844);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(
      _host(
        const Column(
          children: [
            SizedBox(
              height: 160,
              child: ReevUsageBarChart(
                days: [
                  ReevUsageDay(label: 'Mon', value: 0.4, valueLabel: r'$0.40'),
                  ReevUsageDay(label: 'Tue', value: 0.9, valueLabel: r'$0.90'),
                  ReevUsageDay(label: 'Wed', value: 1.4, valueLabel: r'$1.40'),
                ],
              ),
            ),
            ReevTurnTimeline(
              turns: [
                ReevTurn(
                  title: 'Fix bug',
                  timeLabel: '2m ago',
                  statusLabel: 'Done',
                ),
                ReevTurn(
                  title: 'Add dashboard',
                  timeLabel: 'now',
                  status: ReevTurnStatus.current,
                  statusLabel: 'Current',
                  selected: true,
                ),
              ],
            ),
          ],
        ),
      ),
    );
    await t.pump(const Duration(milliseconds: 400));
    await expectLater(
      find.byType(Scaffold),
      matchesGoldenFile('goldens/r4_light.png'),
    );
  });

  testWidgets('question panel header ellipsizes at 2x', (t) async {
    t.view.physicalSize = const Size(390, 844);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(
      _host(
        ReevQuestionPanel(
          questions: const [
            ReevQuestionData(
              header:
                  'Which storage backend should the app use for offline '
                  'first sync of very large project workspaces?',
              question: 'Pick one',
              options: [
                ReevQuestionOption(id: 'sqlite', label: 'sqlite'),
                ReevQuestionOption(id: 'files', label: 'files'),
              ],
            ),
          ],
          labels: ReevQuestionLabels(
            stepOf: _stepOf,
            next: 'Next',
            back: 'Back',
            submit: 'Submit',
            dismiss: 'Dismiss',
            skip: 'Skip',
            otherLabel: 'Other...',
            otherHint: 'Type your answer...',
            multiHint: 'Select all that apply',
            recommended: 'Recommended',
            expandQuestion: 'Expand question',
            collapseQuestion: 'Collapse question',
          ),
          onSubmit: (_) {},
        ),
        scale: 2.0,
      ),
    );
    await t.pump(const Duration(milliseconds: 400));
    await expectLater(
      find.byType(Scaffold),
      matchesGoldenFile('goldens/r4_question_panel_2x.png'),
    );
  });
}
