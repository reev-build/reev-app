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
  });
  final RowMap row;
  final void Function(String parentSessionId, int parentRowId)? onNavigateToRow;
  final ReevModelLabel? modelLabel;
  final Widget Function(BuildContext, String, bool)? assistantTextBuilder;
  final Widget? Function(BuildContext, ToolCallView)? toolRenderer;
  final bool showReasoning;

  static const kinds = [
    'turnHeader', 'userInput', 'assistantText', 'reasoning', 'toolCall',
    'artifact', 'subagent', 'hookInvocation', 'timelineMarker',
  ];

  @override
  Widget build(BuildContext context) {
    final child = switch (row['kind']) {
      'turnHeader' => ReevTurnHeaderRow(view: TurnHeaderView(row)),
      'userInput' => ReevUserInputRow(view: UserInputView(row)),
      'assistantText' => ReevAssistantTextRow(view: AssistantTextView(row), textBuilder: assistantTextBuilder),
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
