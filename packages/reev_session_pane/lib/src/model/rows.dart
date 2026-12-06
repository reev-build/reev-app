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
  const UserInputRow(super.id,
      {required this.text, this.status = SendStatus.sent, this.origin = 'realUser'});
  final String text;
  final SendStatus status;

  /// Wire `origin`. Only `realUser` rows are queries the user typed; the
  /// projection also carries background/goal/mailbox context as user rows.
  final String origin;

  bool get isRealUser => origin == 'realUser';
}

/// Assistant text lifecycle (original v4 row.state).
///
/// [failed] is the turn's answer that never came: the engine reports the
/// failure and deletes the assistant row, so the host synthesizes this one from
/// the failure itself. The reference keeps the failed assistant row and puts
/// Retry in its own action row (ConversationRowView.tsx:1722).
enum AssistantTextState { streaming, complete, interrupted, failed }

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
  bool get failed => state == AssistantTextState.failed;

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
  const ReasoningRow(super.id,
      {required this.text, this.durationMs, this.createdAt, this.streaming = false});
  final String text;

  /// o125 (optional): closed reasoning duration. Null -> "a few seconds".
  final int? durationMs;

  /// While [streaming], the label ticks locally from this instant.
  final DateTime? createdAt;
  final bool streaming;
}

/// Tool calls are opaque to the pane: [toolName] + [payload] are handed to the
/// tool-card builder mounted via [ToolCardBuilder].
class ToolCallRow extends ConversationRow {
  const ToolCallRow(super.id,
      {required this.toolName,
      this.payload = const {},
      this.running = false,
      this.needsAction = false});
  final String toolName;
  final Map<String, Object?> payload;
  final bool running;

  /// The call failed or is waiting on the user (approval / retry). Such a row
  /// renders even when its turn group is collapsed: a failure the user cannot
  /// see is worse than a dead control. Set by the controller from the tool's
  /// own status - never inferred from the input payload.
  final bool needsAction;
}

class SubagentRow extends ConversationRow {
  const SubagentRow(super.id,
      {required this.title,
      this.ended = false,
      this.startedAt,
      this.workId,
      this.cancellable = false});
  final String title;

  /// When the child started (status card elapsed label). Null hides it.
  final DateTime? startedAt;

  /// The child's background work, for a Stop that has a real command behind
  /// it. Null when the projection carries no work id.
  final String? workId;
  final bool cancellable;

  /// The child session has finished. The row stays so the child is still
  /// reachable (reference: the agent summary row persists); it renders as
  /// finished rather than as running work.
  final bool ended;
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

/// How a finished turn ended (reference turnHeader.state once it is not
/// 'running'): completedSuccess, completedInterrupted, failed.
enum WorkedTurnEnd { completed, interrupted, failed }

/// Collapsed "Worked for N s" group: the intermediate tool/reasoning rows of
/// one turn, hidden until expanded (original app behavior).
class WorkedForRow extends ConversationRow {
  const WorkedForRow(super.id,
      {required this.seconds,
      this.items = const [],
      this.running = false,
      this.startedAt,
      this.end = WorkedTurnEnd.completed,
      this.answered = true,
      this.loadingBlocked = false});
  final int seconds;

  /// How the turn ended. Read only once [running] is false. The controller
  /// copies it from the turn's turnHeader row; the default keeps the old
  /// behaviour (a finished turn reads "Worked for").
  final WorkedTurnEnd end;

  /// True when the turn's final assistant text renders outside this group.
  /// False means the group is all the user has of the turn, so it opens by
  /// default (reference assistantHistoryDefaultOpen). Default true keeps the
  /// old behaviour of folding on completion.
  final bool answered;

  /// The live "Working" indicator at the tail of a running turn is hidden.
  /// Reference chatLoadingVisibility.ts shouldShowTurnChatLoading: it is not
  /// the last turn, a permission prompt or AskUserQuestion is pending, a
  /// compact or goal-verifier work is active, a tool row is awaiting approval,
  /// or a compact / goalVerify marker is running. Those surfaces are already
  /// the progress feedback, so a second spinner would duplicate them. The
  /// controller evaluates the predicate (it holds pendingInteractions and
  /// activeWorks); the default shows the indicator as before.
  final bool loadingBlocked;

  /// o125 (optional): control.activeWorks[0].startedAt. While [running] the
  /// header ticks locally from it; null -> [seconds] is shown as given.
  final DateTime? startedAt;
  final List<ConversationRow> items;
  final bool running;
}
