import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';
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
  Future<void> sendQueued(String rowId) async {}

  /// Workspace hooks pending review: review sends the
  /// `requestWorkspaceHookReview` command; dismiss hides the banner for this
  /// session + bundle digest (host-local, not persisted).
  Future<void> reviewWorkspaceHooks() async {}
  Future<void> dismissWorkspaceHooks() async {}

  Future<void> answerPermission(String promptId, String optionId, {String? text}) async {}

  /// Answer (or skip, with an empty list) a docked question prompt.
  Future<void> answerQuestion(String promptId, List<QuestionAnswer> answers) async {}
}

/// Mount point for tool cards (built by the tool-renderer track). Return null
/// to fall back to the generic card.
typedef ToolCardBuilder = Widget? Function(BuildContext context, ToolCallRow row);

/// Mount point for assistant markdown (built by the markdown track).
typedef MarkdownBuilder = Widget Function(
    BuildContext context, String markdown, bool streaming);

/// Host row view. Return null to use the pane's default row. [defaultView] is
/// the already-built default, so a host can wrap it. For an assistant row with
/// a timeLabel the pane still appends its action row (copy, fork, anchor).
typedef RowBuilder = Widget? Function(
    BuildContext context, ConversationRow row, Widget defaultView);

/// What a host composer needs. The pane keeps the permission dock slot (it
/// replaces the composer while a prompt is open) and the queued-message card.
class ComposerSlot {
  const ComposerSlot({
    required this.state,
    required this.controller,
    required this.chipSource,
  });
  final SessionPaneState state;
  final SessionPaneController controller;
  final ChipSource? chipSource;
}

typedef ComposerBuilder = Widget Function(BuildContext context, ComposerSlot slot);

/// Provides chip suggestions (files/mentions) for the composer.
abstract class ChipSource {
  Future<List<ComposerChip>> suggest(String query);
}

/// Host navigation callbacks (R13). Null means the feature is off and the UI
/// element is not rendered.
class SessionPaneHost {
  const SessionPaneHost({
    this.onOpenSubagent,
    this.onOpenArtifact,
    this.onToggleSidebar,
    this.onNewTask,
    this.onToggleTerminal,
    this.onToggleSidePane,
    this.onOpenWorkspace,
    this.onEditUserMessage,
    this.onForkMessage,
    this.onAnchorMessage,
  });
  final VoidCallback? onOpenWorkspace;
  final void Function(String rowId)? onEditUserMessage;
  final void Function(String rowId)? onForkMessage;
  final void Function(String rowId)? onAnchorMessage;
  final VoidCallback? onToggleSidebar;
  final VoidCallback? onNewTask;
  final VoidCallback? onToggleTerminal;
  final VoidCallback? onToggleSidePane;
  final void Function(String id)? onOpenSubagent;
  final void Function(String id)? onOpenArtifact;
}
