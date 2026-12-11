import 'package:flutter/foundation.dart' show listEquals;

import '../logic/workflow_artifacts.dart' show WorkflowCompletionArtifact;
import '../logic/workflow_graph.dart' show WorkflowRun;
import '../logic/workflow_settings_change.dart' show WorkflowSettingsAmendMeta;

/// Conversation rows (see sessionpane-decomposition.md section 1).
/// Unknown kinds must render nothing (forward compatibility).
sealed class ConversationRow {
  const ConversationRow(this.id);
  final String id;
}

class TurnHeaderRow extends ConversationRow {
  const TurnHeaderRow(super.id, {required this.turnIndex});
  final int turnIndex;

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is TurnHeaderRow && other.id == id && other.turnIndex == turnIndex;

  @override
  int get hashCode => Object.hash(TurnHeaderRow, id, turnIndex);
}

enum SendStatus { sent, pending, failed }

class UserInputRow extends ConversationRow {
  const UserInputRow(super.id,
      {required this.text,
      this.status = SendStatus.sent,
      this.origin = 'realUser'});
  final String text;
  final SendStatus status;

  /// Wire `origin`. Only `realUser` rows are queries the user typed; the
  /// projection also carries background/goal/mailbox context as user rows.
  final String origin;

  bool get isRealUser => origin == 'realUser';

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is UserInputRow &&
          other.id == id &&
          other.text == text &&
          other.status == status &&
          other.origin == origin;

  @override
  int get hashCode => Object.hash(UserInputRow, id, text, status, origin);
}

/// Assistant text lifecycle (original v4 row.state).
///
/// [failed] is the turn's answer that never came: the engine reports the
/// failure and deletes the assistant row, so the host synthesizes this one from
/// the failure itself. The reference keeps the failed assistant row and puts
/// Retry in its own action row (ConversationRowView.tsx:1725 @82a618d4).
enum AssistantTextState { streaming, complete, interrupted, failed }

/// The rating on an assistant answer, as the row projects it.
///
/// The wire carries `like` / `dislike`. Anything else - absent, null, a value
/// this build does not know - resolves to null, which is what an unrated row
/// says (reference ConversationRowView.tsx readAssistantFeedback, :241-247).
enum AssistantFeedback {
  like,
  dislike;

  static AssistantFeedback? parse(Object? v) => switch (v) {
        'like' => AssistantFeedback.like,
        'dislike' => AssistantFeedback.dislike,
        _ => null,
      };

  /// The wire word. An unrated row sends null, which clears the rating.
  String get wire => name;
}

class AssistantTextRow extends ConversationRow {
  const AssistantTextRow(super.id,
      {required this.markdown,
      bool streaming = false,
      AssistantTextState? state,
      this.timeLabel,
      this.hideActions = false,
      this.feedback})
      : state = state ??
            (streaming
                ? AssistantTextState.streaming
                : AssistantTextState.complete);
  final String markdown;

  /// streaming: caret, no action row. complete: normal. interrupted: text kept,
  /// "Interrupted" note, action row kept.
  final AssistantTextState state;
  bool get streaming => state == AssistantTextState.streaming;
  bool get interrupted => state == AssistantTextState.interrupted;
  bool get failed => state == AssistantTextState.failed;

  /// The time drawn beside the action icons, when the host has one. Optional
  /// content inside the action row, never the switch that decides whether the
  /// row has one: a reply with no timestamp still offers copy / fork / anchor.
  final String? timeLabel;

  /// True on every segment of a turn except its tail. A turn that keeps
  /// working after a text segment (tools, another thought) has not ended its
  /// reply there, so the action row belongs only on the tail.
  ///
  /// Reference: ConversationRowView draws the bar on
  /// `row.state === "complete" && !hideActions && !deferActions`
  /// (v4/ConversationRowView.tsx:1715 @82a618d4), with the host deciding
  /// hideActions per segment. Before this flag the pane used the presence of
  /// [timeLabel] as the tail signal, which made the timestamp the switch that
  /// drew the bar.
  final bool hideActions;

  /// The rating the row projects, or null when it carries none. The pair's lit
  /// state comes from here, so a re-projection after a tap wins over the tap.
  final AssistantFeedback? feedback;

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is AssistantTextRow &&
          other.id == id &&
          other.markdown == markdown &&
          other.state == state &&
          other.timeLabel == timeLabel &&
          other.hideActions == hideActions &&
          other.feedback == feedback;

  @override
  int get hashCode =>
      Object.hash(
          AssistantTextRow, id, markdown, state, timeLabel, hideActions, feedback);
}

/// A user message waiting to be sent (editable card with cancel / send).
class QueuedInputRow extends ConversationRow {
  const QueuedInputRow(super.id, {required this.text});
  final String text;

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is QueuedInputRow && other.id == id && other.text == text;

  @override
  int get hashCode => Object.hash(QueuedInputRow, id, text);
}

class ReasoningRow extends ConversationRow {
  const ReasoningRow(super.id,
      {required this.text,
      this.durationMs,
      this.createdAt,
      this.streaming = false});
  final String text;

  /// o125 (optional): closed reasoning duration. Null -> "a few seconds".
  final int? durationMs;

  /// While [streaming], the label ticks locally from this instant.
  final DateTime? createdAt;
  final bool streaming;

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is ReasoningRow &&
          other.id == id &&
          other.text == text &&
          other.durationMs == durationMs &&
          other.createdAt == createdAt &&
          other.streaming == streaming;

  @override
  int get hashCode =>
      Object.hash(ReasoningRow, id, text, durationMs, createdAt, streaming);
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

  /// The card draws from a handful of payload keys, and the payload map is
  /// rebuilt on every delta, so comparing it whole would cost more than the
  /// rebuild it avoids. This is what equality looks at instead: the tool name
  /// (a field), and the payload values a rendered surface can read. A payload
  /// change that is none of these compares equal, which is the known limit.
  ///
  /// `outputPath` and `truncated` are in the set because a surface renders
  /// them: a long command writes its file when it finishes, and a path that
  /// arrives without a rebuild leaves a reader looking at a running command
  /// that finished ten minutes ago. Anything else a surface starts rendering
  /// from the payload has to be added here too, or it will be read once and
  /// never again.
  (int?, Object?, Object?, Object?, Object?, Object?) get _payloadFingerprint {
    final out = payload['output'];
    return (
      out is String ? out.length : null,
      payload['status'],
      payload['subLabel'],
      payload['isError'],
      payload['outputPath'],
      payload['truncated'],
    );
  }

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is ToolCallRow &&
          other.id == id &&
          other.toolName == toolName &&
          other.running == running &&
          other.needsAction == needsAction &&
          other._payloadFingerprint == _payloadFingerprint;

  @override
  int get hashCode => Object.hash(
      ToolCallRow, id, toolName, running, needsAction, _payloadFingerprint);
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

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is SubagentRow &&
          other.id == id &&
          other.title == title &&
          other.ended == ended &&
          other.startedAt == startedAt &&
          other.workId == workId &&
          other.cancellable == cancellable;

  @override
  int get hashCode => Object.hash(
      SubagentRow, id, title, ended, startedAt, workId, cancellable);
}

class ArtifactRow extends ConversationRow {
  const ArtifactRow(super.id, {required this.title});
  final String title;

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is ArtifactRow && other.id == id && other.title == title;

  @override
  int get hashCode => Object.hash(ArtifactRow, id, title);
}

/// [notice] is a host statement in the transcript (for example the answer to a
/// slash command that never reached the model). It is a fact, not a failure,
/// so it renders as plain wrapped text in the subtle colour, not as an error.
enum MarkerType { compact, forkNotice, goalVerify, modelChange, notice }

class TimelineMarkerRow extends ConversationRow {
  const TimelineMarkerRow(super.id, {required this.type, this.label = ''});
  final MarkerType type;
  final String label;

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is TimelineMarkerRow &&
          other.id == id &&
          other.type == type &&
          other.label == label;

  @override
  int get hashCode => Object.hash(TimelineMarkerRow, id, type, label);
}

/// Unknown wire kind. Renders as SizedBox.shrink.
class UnknownRow extends ConversationRow {
  const UnknownRow(super.id, this.kind);
  final String kind;

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is UnknownRow && other.id == id && other.kind == kind;

  @override
  int get hashCode => Object.hash(UnknownRow, id, kind);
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

  /// Seconds the group reports, or null when the turn has no measured duration
  /// (no start was ever observed). Null renders no duration at all: a zero would
  /// read as a fast turn, and a placeholder would be an invention of its own.
  final int? seconds;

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

  /// [seconds] is deliberately not compared. While a turn runs it changes every
  /// second, and the header ticks the number locally from [startedAt] instead of
  /// waiting for a new row, so comparing it would make identical content
  /// compare unequal once a second for no rendering change. Reading it freshly
  /// is worse: the controller computes it through _turnSeconds, which writes
  /// _turnStartMs / _turnFrozenSec, so an equality that recomputed it would
  /// mutate controller state.
  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is WorkedForRow &&
          other.id == id &&
          listEquals(other.items, items) &&
          other.running == running &&
          other.startedAt == startedAt &&
          other.end == end &&
          other.answered == answered &&
          other.loadingBlocked == loadingBlocked;

  @override
  int get hashCode => Object.hash(WorkedForRow, id, Object.hashAll(items),
      running, startedAt, end, answered, loadingBlocked);
}

/// One workflow run's digest at the turn tail. The reference renders the run
/// card under the turn that launched the run; here the controller emits this
/// row keyed on the run's `toolCallId`, so the digest lands at the tail of the
/// turn that started it.
///
/// The row carries the projection the host already sends (`workflowRuns.runs`)
/// and invents nothing. `run.resumable` is the whole resume gate.
/// One changed file in a turn's summary (v4ConversationFileChangesResult
/// items[]: path, additions, deletions).
typedef ChangedFile = ({String path, int added, int removed});

/// The turn's file-change summary, drawn at the turn's tail. The reference
/// mounts it there and nowhere else: v4/ConversationTurnGroup.tsx:1579 puts
/// ConversationFileSummaryPanel after the workflow completion and digest
/// blocks and before the assistant work items, gated on the turn header
/// carrying fileChanges. The per-file detail list behind it is the
/// v4/conversation/fileChanges read (reev-protocol/src/hub.rs:1729).
class ChangeSummaryRow extends ConversationRow {
  const ChangeSummaryRow(super.id,
      {required this.files, this.state = 'active'});

  final List<ChangedFile> files;

  /// Wire `state`: 'active' | 'reverted' (v4ConversationFileChangesResult).
  /// Only 'reverted' changes the panel's label.
  final String state;

  int get added => files.fold(0, (a, f) => a + f.added);
  int get removed => files.fold(0, (a, f) => a + f.removed);

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is ChangeSummaryRow &&
          other.id == id &&
          other.state == state &&
          other.files.length == files.length &&
          [for (var i = 0; i < files.length; i++) files[i] == other.files[i]]
              .every((same) => same);

  @override
  int get hashCode => Object.hash(id, state, files.length, added, removed);
}

class WorkflowRunRow extends ConversationRow {
  const WorkflowRunRow(super.id,
      {required this.runId,
      this.name,
      required this.run,
      this.toolCallId,
      this.artifacts = const [],
      this.truncated = false,
      this.nodesTotal,
      this.settingsAmend,
      this.settingsAmendAtMs,
      this.settingsProviderName});

  final String runId;

  /// Workflow display name for the digest header, or null when the run has
  /// none. Null is the honest value: the run object carries no name of its own
  /// (the v4 reducer builds it from runId, toolCallId, status, usage, actors,
  /// nodes, lastEventSequence - backend/crates/reev-services/src/v4_workflow/
  /// reducer.rs:70-76), so the name comes from the tool call that launched it.
  /// The card draws the catalog's own word when this is null, which is what the
  /// reference does (run.name ?? chat.toolCall.workflow.graph.phase.workflow,
  /// ref-TaskWorkflowRunLines.tsx:83); it never draws the run id.
  final String? name;

  /// The live projection's run (v4 `workflowRuns.runs[i]`).
  final WorkflowRun run;

  /// The tool call that launched this run. The digest's stage line needs the
  /// launching row's graph; the renderer resolves it by this id.
  final String? toolCallId;

  /// `run.artifacts`, resolved to completion artifacts (artifact strip).
  final List<WorkflowCompletionArtifact> artifacts;

  /// The instance table stopped at the maxNodes boundary.
  final bool truncated;

  /// In-table + out-of-table step total; null = the listed nodes are all.
  final int? nodesTotal;

  /// The run's settings amendment, rendered as its own row above the digest.
  final WorkflowSettingsAmendMeta? settingsAmend;
  final int? settingsAmendAtMs;
  final String? Function(String providerId)? settingsProviderName;
}
