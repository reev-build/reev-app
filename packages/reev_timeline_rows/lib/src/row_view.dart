import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'marker_rows.dart';
import 'message_rows.dart';
import 'views.dart';
import 'work_rows.dart';

/// Row dispatch (mirrors ConversationRowViewImpl). Unknown kinds render
/// nothing, like the original `default: return null`.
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

  static const kinds = [
    'turnHeader', 'userInput', 'assistantText', 'reasoning', 'toolCall',
    'artifact', 'subagent', 'hookInvocation', 'timelineMarker',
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
              : (fb) => onAssistantFeedback!(AssistantTextView(row).rowId, fb)),
      'reasoning' => showReasoning ? ReevReasoningRowView(view: ReasoningView(row)) : null,
      'toolCall' => ReevToolCallRow(view: ToolCallView(row), rendererFor: toolRenderer),
      'artifact' => ReevArtifactRow(view: ArtifactView(row)),
      'subagent' => ReevSubagentRow(view: SubagentView(row)),
      'hookInvocation' => ReevHookInvocationRow(view: HookInvocationView(row)),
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
