import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import '../l10n/strings.dart';
import '../model/state.dart';

/// Ask-user questionnaire docked in the composer slot. Uses the design
/// system's ReevQuestionPanel (progress, option cards, Other free text,
/// Back / Skip / Next-Submit); this widget only maps the pane model.
///
/// Row 102: when the engine has a deadline of its own for this question
/// (`autoResolution`), the dock counts it down. The reference draws the same
/// number as a button in the dialog's footer (ElicitationDialog.tsx:943-961,
/// `chat.elicitation.countdownSeconds`) and only inside the window the engine
/// declares (:53-71). Ours draws the number and nothing else: stopping the
/// countdown is the engine's `snoozeInteractionAutoResolution` command, which
/// this client has no command for yet, so a "stop" here would be a control that
/// cannot keep its promise.
class QuestionDock extends StatefulWidget {
  const QuestionDock(
      {super.key,
      required this.prompt,
      required this.onAnswer,
      this.onDismiss,
      this.nowMs});

  final QuestionPrompt prompt;
  final Future<void> Function(List<QuestionAnswer> answers) onAnswer;

  /// The reference's Dismiss: declines the request itself, from any question.
  final Future<void> Function()? onDismiss;

  /// Wall clock in epoch ms, for tests. Defaults to the system clock.
  final int Function()? nowMs;

  @override
  State<QuestionDock> createState() => _QuestionDockState();
}

class _QuestionDockState extends State<QuestionDock> {
  Timer? _tick;
  late int _now = _read();

  int _read() =>
      (widget.nowMs ?? () => DateTime.now().millisecondsSinceEpoch)();

  QuestionAutoResolution? get _auto => widget.prompt.autoResolution;

  @override
  void initState() {
    super.initState();
    _sync();
  }

  @override
  void didUpdateWidget(covariant QuestionDock old) {
    super.didUpdateWidget(old);
    // A new prompt is a new deadline: read the clock again rather than carry
    // the previous question's second count into this one.
    if (old.prompt.id != widget.prompt.id) _now = _read();
    _sync();
  }

  @override
  void dispose() {
    _tick?.cancel();
    super.dispose();
  }

  /// Runs the once-a-second tick only while there is a deadline still ahead.
  /// Nothing ticks for a question that waits for the user indefinitely.
  void _sync() {
    final a = _auto;
    final ahead = a != null && !a.snoozed && _now < a.deadlineAtMs;
    if (!ahead) {
      _tick?.cancel();
      _tick = null;
      return;
    }
    _tick ??= Timer.periodic(const Duration(seconds: 1), (_) => _tickOnce());
  }

  void _tickOnce() {
    if (!mounted) return;
    setState(() => _now = _read());
    final a = _auto;
    if (a == null || a.snoozed || _now >= a.deadlineAtMs) {
      _tick?.cancel();
      _tick = null;
    }
  }

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final colors = context.colors;
    final a = _auto;
    final remainingMs = a == null ? 0 : a.deadlineAtMs - _now;
    final counting = a != null && !a.snoozed && _now >= a.visibleAtMs && remainingMs > 0;
    // getElicitationCountdownSeconds (:60-67): whole seconds left, floored and
    // never below 1, so the last second reads "1s" instead of a clock at zero.
    final seconds = counting ? math.max(1, remainingMs ~/ 1000) : 0;
    return Padding(
      key: const Key('question-dock'),
      padding: EdgeInsets.fromLTRB(
          10, 4, 10, MediaQuery.paddingOf(context).bottom + 12),
      child: ConstrainedBox(
        constraints:
            BoxConstraints(maxHeight: MediaQuery.sizeOf(context).height * 0.7),
        child: SingleChildScrollView(
            child: Column(mainAxisSize: MainAxisSize.min, children: [
          ReevQuestionPanel(
            questions: [
              for (final it in widget.prompt.items)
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
            onDismiss: widget.onDismiss,
            onSubmit: (answers) => widget.onAnswer([
              for (var i = 0; i < answers.length; i++)
                QuestionAnswer(widget.prompt.items[i].id,
                    answers[i].selected.toList(),
                    otherText: answers[i].other.trim().isEmpty
                        ? null
                        : answers[i].other.trim()),
            ]),
          ),
          if (counting)
            Padding(
              padding: const EdgeInsets.only(top: 6),
              child: Container(
                key: const Key('question-countdown'),
                padding:
                    const EdgeInsets.symmetric(horizontal: 10, vertical: 4),
                decoration: BoxDecoration(
                  borderRadius: BorderRadius.circular(999),
                  border: Border.all(color: colors.border),
                ),
                child: Text(
                  s.tf('chatElicitationCountdownSeconds',
                      {'seconds': '$seconds'}),
                  style: Theme.of(context)
                      .textTheme
                      .bodySmall
                      ?.copyWith(color: colors.foregroundSubtle),
                ),
              ),
            ),
        ])),
      ),
    );
  }
}
