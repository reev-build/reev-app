/// Conversation rows (see sessionpane-decomposition.md section 1).
/// Unknown kinds must render nothing (forward compatibility).
sealed class ConversationRow {
  const ConversationRow(this.id);
  final String id;
}

class TurnHeaderRow extends ConversationRow {
  const TurnHeaderRow(super.id, {required this.turnIndex});
  final int turnIndex;
}

enum SendStatus { sent, pending, failed }

class UserInputRow extends ConversationRow {
  const UserInputRow(super.id, {required this.text, this.status = SendStatus.sent});
  final String text;
  final SendStatus status;
}

/// Assistant text lifecycle (original v4 row.state).
enum AssistantTextState { streaming, complete, interrupted }

class AssistantTextRow extends ConversationRow {
  const AssistantTextRow(super.id,
      {required this.markdown, bool streaming = false, AssistantTextState? state, this.timeLabel})
      : state = state ?? (streaming ? AssistantTextState.streaming : AssistantTextState.complete);
  final String markdown;

  /// streaming: caret, no action row. complete: normal. interrupted: text kept,
  /// "Interrupted" note, action row kept.
  final AssistantTextState state;
  bool get streaming => state == AssistantTextState.streaming;
  bool get interrupted => state == AssistantTextState.interrupted;

  /// Set on the final answer of a turn: shows the copy / fork / anchor action
  /// row with this time label under the text.
  final String? timeLabel;
}

/// A user message waiting to be sent (editable card with cancel / send).
class QueuedInputRow extends ConversationRow {
  const QueuedInputRow(super.id, {required this.text});
  final String text;
}

class ReasoningRow extends ConversationRow {
  const ReasoningRow(super.id, {required this.text});
  final String text;
}

/// Tool calls are opaque to the pane: [toolName] + [payload] are handed to the
/// tool-card builder mounted via [ToolCardBuilder].
class ToolCallRow extends ConversationRow {
  const ToolCallRow(super.id,
      {required this.toolName, this.payload = const {}, this.running = false});
  final String toolName;
  final Map<String, Object?> payload;
  final bool running;
}

class SubagentRow extends ConversationRow {
  const SubagentRow(super.id, {required this.title});
  final String title;
}

class ArtifactRow extends ConversationRow {
  const ArtifactRow(super.id, {required this.title});
  final String title;
}

enum MarkerType { compact, forkNotice, goalVerify, modelChange }

class TimelineMarkerRow extends ConversationRow {
  const TimelineMarkerRow(super.id, {required this.type, this.label = ''});
  final MarkerType type;
  final String label;
}

/// Unknown wire kind. Renders as SizedBox.shrink.
class UnknownRow extends ConversationRow {
  const UnknownRow(super.id, this.kind);
  final String kind;
}

/// Collapsed "Worked for N s" group: the intermediate tool/reasoning rows of
/// one turn, hidden until expanded (original app behavior).
class WorkedForRow extends ConversationRow {
  const WorkedForRow(super.id, {required this.seconds, this.items = const [], this.running = false});
  final int seconds;

  /// Live turn: label reads "Working for N s", rows stay visible, no chevron.
  final bool running;
  final List<ConversationRow> items;
}
