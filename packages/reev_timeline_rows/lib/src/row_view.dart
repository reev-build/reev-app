import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'marker_rows.dart';
import 'message_rows.dart';
import 'strings.dart';
import 'views.dart';
import 'work_rows.dart';

/// Row dispatch (mirrors ConversationRowViewImpl). Unknown kinds render
/// nothing, like the original `default: return null`; a row whose kind this
/// build knows but cannot read is `unreadable`, and that one is drawn.
class ReevConversationRowView extends StatelessWidget {
  const ReevConversationRowView({
    super.key,
    required this.row,
    this.onNavigateToRow,
    this.modelLabel,
    this.assistantTextBuilder,
    this.toolRenderer,
    this.showReasoning = true,
    this.onEditUserInput,
    this.onForkAssistant,
    this.onSpeakAssistant,
    this.speakingRowId,
    this.onAssistantFeedback,
    this.onRetryStrongerAssistant,
    this.retryStrongerRowId,
    this.hookInvocations = const [],
    this.onHookDetails,
  });
  final RowMap row;
  final void Function(String parentSessionId, int parentRowId)? onNavigateToRow;
  final ReevModelLabel? modelLabel;
  final Widget Function(BuildContext, String, bool)? assistantTextBuilder;
  final Widget? Function(BuildContext, ToolCallView)? toolRenderer;
  final bool showReasoning;

  /// Host actions (reference: edit/fork render only when the host supplies
  /// them). Keyed by the row's wire id.
  final void Function(int rowId)? onEditUserInput;
  final void Function(int rowId)? onForkAssistant;

  /// Read-aloud for an assistant reply: (row wire id, the reply text to speak).
  /// [speakingRowId] is the reply currently being read (shows Stop).
  final void Function(int rowId, String text)? onSpeakAssistant;
  final int? speakingRowId;

  /// Like / dislike on a reply: (row wire id, the new rating or null to clear
  /// it). Null hides the pair. The host persists it and the row reverts when
  /// the write does not land.
  final Future<bool> Function(int rowId, String? feedback)? onAssistantFeedback;

  /// Retry the answer with a stronger model: (row wire id). The host chooses
  /// the target - the last complete answer - and null hides the entry.
  /// Reference ConversationAssistantTextActions `onRetry`,
  /// v4/ConversationRowView.tsx:1726 @82a618d4: the control lives in the
  /// reply's own complete-only action bar.
  final void Function(int rowId)? onRetryStrongerAssistant;
  final int? retryStrongerRowId;

  /// The turn's hook invocations for the reply's details entry, and the host's
  /// way of opening them. Empty hides the entry; a null callback does too.
  final List<HookInvocationView> hookInvocations;
  final VoidCallback? onHookDetails;

  static const kinds = [
    'turnHeader', 'userInput', 'assistantText', 'reasoning', 'toolCall',
    'artifact', 'subagent', 'hookInvocation', 'timelineMarker', 'unreadable',
  ];

  @override
  Widget build(BuildContext context) {
    final child = switch (row['kind']) {
      'turnHeader' => ReevTurnHeaderRow(view: TurnHeaderView(row)),
      'userInput' => ReevUserInputRow(
          view: UserInputView(row),
          onEdit: onEditUserInput == null ? null : () => onEditUserInput!(UserInputView(row).rowId)),
      'assistantText' => ReevAssistantTextRow(
          view: AssistantTextView(row),
          hookInvocations: hookInvocations,
          onHookDetails: onHookDetails,
          textBuilder: assistantTextBuilder,
          onFork: onForkAssistant == null ? null : () => onForkAssistant!(AssistantTextView(row).rowId),
          onSpeak: onSpeakAssistant == null
              ? null
              : () {
                  final v = AssistantTextView(row);
                  onSpeakAssistant!(v.rowId, v.copyText ?? v.text);
                },
          speaking: speakingRowId != null && speakingRowId == AssistantTextView(row).rowId,
          onFeedback: onAssistantFeedback == null
              ? null
              : (fb) => onAssistantFeedback!(AssistantTextView(row).rowId, fb),
          onRetryStronger: onRetryStrongerAssistant == null ||
                  retryStrongerRowId != AssistantTextView(row).rowId
              ? null
              : () => onRetryStrongerAssistant!(AssistantTextView(row).rowId)),
      'reasoning' => showReasoning ? ReevReasoningRowView(view: ReasoningView(row)) : null,
      'toolCall' => ReevToolCallRow(view: ToolCallView(row), rendererFor: toolRenderer),
      'artifact' => ReevArtifactRow(view: ArtifactView(row)),
      'subagent' => ReevSubagentRow(view: SubagentView(row)),
      'hookInvocation' => ReevHookInvocationRow(view: HookInvocationView(row)),
      'unreadable' => const ReevUnreadableRow(),
      'timelineMarker' => ReevTimelineMarkerRow(
          view: TimelineMarkerView(row),
          onNavigateToRow: onNavigateToRow,
          modelLabel: modelLabel ?? ((p, m) => p.isEmpty ? m : '$p/$m'),
        ),
      _ => null,
    };
    if (child == null) return const SizedBox.shrink();
    return Padding(
      key: ValueKey('row-${row['rowId']}'),
      padding: const EdgeInsetsDirectional.symmetric(horizontal: ReevSpacing.s4, vertical: ReevSpacing.s1),
      child: child,
    );
  }
}

/// A row this build cannot read: a kind the protocol knows and this build does
/// not (reference ConversationRowView.tsx:258-281 @82a618d4, UnreadableRowView).
///
/// The reference draws this instead of returning null, and the comment there
/// says why: a silent skip reads as a lost message, which is a worse answer
/// than one line saying the row could not be read, and the row keeps its place
/// so the turns around it do not shift. Neutral chrome, not a warning colour:
/// the conversation itself did not fail.
class ReevUnreadableRow extends StatelessWidget {
  const ReevUnreadableRow({super.key});

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return Container(
      key: const Key('unreadable-row'),
      padding: const EdgeInsetsDirectional.symmetric(
        horizontal: ReevSpacing.s3,
        vertical: ReevSpacing.s2,
      ),
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(ReevSpacing.s2),
        border: Border.all(color: colors.border.withValues(alpha: 0.6)),
      ),
      child: Row(
        children: [
          Icon(Icons.info_outline, size: 14, color: colors.foregroundSubtle),
          const SizedBox(width: ReevSpacing.s2),
          Flexible(
            child: Text(
              ReevRowStrings.of(context).call('conversation.row.unreadable'),
              style: context.typography.xs.copyWith(color: colors.foregroundSubtle),
            ),
          ),
        ],
      ),
    );
  }
}
