import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import '../l10n/strings.dart';
import '../model/state.dart';

/// Ask-user questionnaire docked in the composer slot. Uses the design
/// system's ReevQuestionPanel (progress, option cards, Other free text,
/// Back / Skip / Next-Submit); this widget only maps the pane model.
class QuestionDock extends StatelessWidget {
  const QuestionDock(
      {super.key,
      required this.prompt,
      required this.onAnswer,
      this.onDismiss});
  final QuestionPrompt prompt;
  final Future<void> Function(List<QuestionAnswer> answers) onAnswer;

  /// The reference's Dismiss: declines the request itself, from any question.
  final Future<void> Function()? onDismiss;

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    return Padding(
      key: const Key('question-dock'),
      padding: EdgeInsets.fromLTRB(
          10, 4, 10, MediaQuery.paddingOf(context).bottom + 12),
      child: ConstrainedBox(
        constraints:
            BoxConstraints(maxHeight: MediaQuery.sizeOf(context).height * 0.7),
        child: SingleChildScrollView(
            child: ReevQuestionPanel(
          questions: [
            for (final it in prompt.items)
              ReevQuestionData(
                header: it.header ?? s.t('question'),
                question: it.question,
                multiSelect: it.multiSelect,
                allowOther: it.allowOther,
                options: [
                  for (final o in it.options)
                    ReevQuestionOption(
                        id: o.id,
                        label: o.label,
                        description: o.description,
                        recommended: o.recommended),
                ],
              ),
          ],
          labels: ReevQuestionLabels(
            stepOf: (i, n) => s.of2(i, n),
            next: s.t('next'),
            back: s.t('back'),
            submit: s.t('submit'),
            skip: s.t('skip'),
            dismiss: s.t('questionDismiss'),
            otherLabel: s.t('other'),
            otherHint: s.t('otherHint'),
            multiHint: s.t('multiHint'),
            recommended: s.t('recommended'),
            expandQuestion: s.t('expandQuestion'),
            collapseQuestion: s.t('collapseQuestion'),
          ),
          onDismiss: onDismiss,
          onSubmit: (answers) => onAnswer([
            for (var i = 0; i < answers.length; i++)
              QuestionAnswer(prompt.items[i].id, answers[i].selected.toList(),
                  otherText: answers[i].other.trim().isEmpty
                      ? null
                      : answers[i].other.trim()),
          ]),
        )),
      ),
    );
  }
}
