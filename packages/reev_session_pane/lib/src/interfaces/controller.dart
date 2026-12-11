import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';
import '../logic/mention_routing.dart';
import '../logic/mention_types.dart';
import '../model/rows.dart';
import '../model/state.dart';

/// Contract between the pane and the state layer. The real implementation
/// (Riverpod notifier over the Rust V4 relay) lives elsewhere; the pane only
/// depends on this interface.
abstract class SessionPaneController {
  ValueListenable<SessionPaneState> get state;
  Future<void> sendText(String text, List<ComposerChip> chips);
  Future<void> stop();
  Future<void> setMode(ApprovalMode mode);
  Future<void> loadOlder();
  void dismissBanner(String id);

  /// Answer a docked permission prompt. [text] is set for free-text options.
  /// Queued (not yet sent) user message card: cancel / send now.
  Future<void> cancelQueued(String rowId) async {}

  /// Resume a paused queue (setAutoDrain(true)). No-op by default.
  Future<void> resumeQueue() async {}

  /// Dismiss the quota banner (renderer-local). No-op by default.
  void dismissQuotaBanner() {}

  /// Optional quota-banner action (upgrade / switch model). Null hides it.
  void quotaBannerAction() {}
  Future<void> sendQueued(String rowId) async {}

  /// Edit the text of a queued message (original queue panel inline edit).
  Future<void> editQueued(String rowId, String newText) async {}

  /// Move a queued message one step ([direction] -1 up / +1 down)
  /// (original queue panel drag reorder).
  Future<void> moveQueued(String rowId, int direction) async {}

  /// Workspace hooks pending review: review sends the
  /// `requestWorkspaceHookReview` command; dismiss hides the banner for this
  /// session + bundle digest (host-local, not persisted).
  Future<void> reviewWorkspaceHooks() async {}
  Future<void> dismissWorkspaceHooks() async {}

  /// Re-send a user message whose send failed.
  Future<void> retrySend(String rowId) async {}

  /// Retry the failed turn (error banner Retry).
  Future<void> retry() async {}

  /// Open the model picker for this session (model-config error banner).
  /// No-op by default: hosts without a picker keep the banner text only.
  void openModelPicker() {}

  /// Re-open the relay link (offline bar Reconnect).
  Future<void> reconnect() async {}

  /// Pick attachments for the composer strip (null/empty: nothing picked).
  /// Hosts return chips already marked uploading/failed as needed.
  Future<List<ComposerChip>> pickAttachments() async => const [];

  /// Retry a failed attachment upload.
  Future<void> retryAttachment(String chipId) async {}

  Future<void> answerPermission(String promptId, String optionId,
      {String? text}) async {}

  /// Answer (or skip, with an empty list) a docked question prompt.
  ///
  /// A submitted answer list is always an accept, even when it is empty:
  /// AskUserQuestion is optional clarification, and the agent continues with
  /// whatever it was given. [decline] is the dismiss path (the reference's
  /// chat.elicitation.dismiss, which responds "decline"), never an empty
  /// submit.
  Future<void> answerQuestion(String promptId, List<QuestionAnswer> answers,
      {bool decline = false}) async {}
}

/// Mount point for tool cards (built by the tool-renderer track). Return null
/// to fall back to the generic card.
typedef ToolCardBuilder = Widget? Function(
    BuildContext context, ToolCallRow row);

/// Mount point for assistant markdown (built by the markdown track).
typedef MarkdownBuilder = Widget Function(
    BuildContext context, String markdown, bool streaming);

/// Host row view. Return null to use the pane's default row. [defaultView] is
/// the already-built default, so a host can wrap it - and it is the default
/// that carries the assistant action row (copy, fork, anchor, timestamp on a
/// complete turn tail). A row the host builds itself is the whole row: the pane
/// does not append a second action row under it.
typedef RowBuilder = Widget? Function(
    BuildContext context, ConversationRow row, Widget defaultView);

/// What a host composer needs. The pane keeps the permission dock slot (it
/// replaces the composer while a prompt is open) and the queued-message card.
class ComposerSlot {
  const ComposerSlot({
    required this.state,
    required this.controller,
    required this.chipSource,
    this.mentionSource,
    this.slashSource,
    this.onWhiteboardMentionSelected,
  });
  final SessionPaneState state;
  final SessionPaneController controller;
  final ChipSource? chipSource;
  final ComposerMentionSource? mentionSource;
  final ComposerSlashSource? slashSource;
  final void Function(String boardId)? onWhiteboardMentionSelected;
}

typedef ComposerBuilder = Widget Function(
    BuildContext context, ComposerSlot slot);

/// Provides chip suggestions (files/mentions) for the composer. Legacy
/// single-group @ source; prefer [ComposerMentionSource].
abstract class ChipSource {
  Future<List<ComposerChip>> suggest(String query);
}

/// Per-category mention provider behind the @ / # / $ panels. Mirrors the
/// original provider hooks: the pane asks only for the groups the active
/// trigger routes to, passes the raw query, and applies the shared fuzzy
/// filter itself for every category except files (whose search is
/// host-side, like fileService.searchWorkspaceFiles).
abstract class ComposerMentionSource {
  Future<List<MentionItem>> fetch(MentionRequest request);
}

class MentionRequest {
  const MentionRequest({
    required this.category,
    required this.trigger,
    required this.query,
    required this.workspaceScope,
  });
  final MentionCategory category;

  /// The trigger that opened the panel: '@' | '#' | '$'.
  final String trigger;
  final String query;

  /// Sessions only: current-workspace for '@', same-authority for '#'.
  final SessionMentionWorkspaceScope workspaceScope;
}

/// One row in the `/` panel. [group] order follows the original
/// SlashCommandPlugin: commands first (CLI catalog, then app commands),
/// then skills, then subagents.
enum SlashSuggestionGroup { commands, skills, subagents }

class SlashSuggestion {
  const SlashSuggestion({
    required this.id,
    required this.label,
    required this.value,
    required this.group,
    this.description = '',
    this.keywords = const [],
    this.onRun,
  });
  final String id;
  final String label;
  final String value;
  final SlashSuggestionGroup group;
  final String description;
  final List<String> keywords;

  /// App-layer commands run on select: the `/token` is removed from the
  /// input and this callback fires; nothing is inserted or sent.
  final VoidCallback? onRun;
  bool get isAppCommand => onRun != null;
}

/// CLI catalog + skills + subagents behind the `/` panel.
abstract class ComposerSlashSource {
  Future<List<SlashSuggestion>> fetch(String query);
}

/// Host navigation callbacks (R13). Null means the feature is off and the UI
/// element is not rendered.
class SessionPaneHost {
  const SessionPaneHost({
    this.onOpenSubagent,
    this.onOpenArtifact,
    this.onToggleSidebar,
    this.onFind,
    this.onNewTask,
    this.onToggleTerminal,
    this.onToggleSidePane,
    this.onOpenWorkspace,
    this.onRenameTask,
    this.onTaskActions,
    this.onEditUserMessage,
    this.onForkMessage,
    this.onRewindFiles,
    this.canRewindFiles,
    this.onAssistantFeedback,
    this.onRetryStronger,
    this.retryStrongerRowId,
    this.onRetryMessage,
    this.onOpenWorkflowRun,
    this.onResumeWorkflow,
    this.onCancelWorkflow,
  });
  final VoidCallback? onOpenWorkspace;

  /// The task title is the rename affordance (reference
  /// WorkspaceHeaderSections.tsx:468-560 @82a618d4: the title names the task and
  /// the workspace/git facts live in their own popover). Null leaves the title
  /// as plain text; it never falls back to [onOpenWorkspace], because a title
  /// that navigates somewhere else is the defect this callback exists to fix.
  final VoidCallback? onRenameTask;

  /// The header's more/ellipsis action: rename, archive, pin, mark unread and
  /// the rest of the task actions the reference puts behind
  /// WorkspaceHeaderSections.tsx:583-600 @82a618d4. Null hides the button.
  final VoidCallback? onTaskActions;

  final void Function(String rowId)? onEditUserMessage;
  final void Function(String rowId)? onForkMessage;

  /// Opens the rewind preview for the turn whose change summary is this row.
  /// Null hides the panel's rewind entry (reference
  /// v4/ConversationFileSummaryPanel.tsx:131-135 gates the button on the host
  /// serving both the preview and the apply).
  final void Function(String rowId)? onRewindFiles;

  /// Whether this row's turn header claims the rewind (`actions.canRewindFiles == true`).
  /// The summary card draws its entry only when this says so: absence is the normal state
  /// for a turn with nothing to rewind, and a drawn control that cannot act promises
  /// something the wire never said. Null is treated as false.
  final bool Function(String rowId)? canRewindFiles;

  /// Persists the rating on a complete assistant answer. Null means the surface
  /// is off and the pair is not rendered. Returns false when the dispatch did
  /// not land - the row then goes back to what it actually says rather than
  /// keeping a rating that was never stored (reference
  /// ConversationRowView.tsx:1528-1549 @82a618d4).
  final Future<bool> Function(String rowId, AssistantFeedback? feedback)?
      onAssistantFeedback;

  /// Re-runs the last turn one model tier up. The button shows only on the row
  /// whose id is [retryStrongerRowId] (the last completed assistant answer;
  /// the host sets it to null while streaming or at the top tier).
  final void Function(String rowId)? onRetryStronger;
  final String? retryStrongerRowId;

  /// Retry the failed turn from the failed assistant row's own action row
  /// (reference ConversationRowView.tsx:1722 @82a618d4). The row's id is the synthetic
  /// one the host built, so the host decides what to resend.
  final void Function(String rowId)? onRetryMessage;
  final VoidCallback? onToggleSidebar;

  /// Opens find inside the conversation. Null hides the header action.
  final VoidCallback? onFind;
  final VoidCallback? onNewTask;
  final VoidCallback? onToggleTerminal;
  final VoidCallback? onToggleSidePane;
  final void Function(String id)? onOpenSubagent;
  final void Function(String id)? onOpenArtifact;

  /// Open a workflow run's details; a [phaseId] lands the details page on that
  /// station.
  final void Function(String runId, {String? phaseId})? onOpenWorkflowRun;

  /// Resume a stopped run. The digest renders the control only when the run's
  /// own `resumable` flag is true and this is given - the flag is the whole
  /// gate, never a heuristic on top of it.
  ///
  /// The returned future completes when the host answers: a refusal arrives as a
  /// TransportError whose message is the host's own sentence ("No journal for run
  /// X."), and the digest shows it next to the row instead of dropping it.
  final Future<void> Function(String runId)? onResumeWorkflow;

  /// Stop a running run. Shares the digest's header slot with resume.
  ///
  /// Returns the host's own sentence when the cancel was refused, null when it was
  /// accepted. The sentence is the row's to show: a stop control that answers a tap
  /// by going dead - disabled, no message, run still going - is worse than no control.
  final Future<String?> Function(String runId)? onCancelWorkflow;
}
