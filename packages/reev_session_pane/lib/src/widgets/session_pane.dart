import 'package:flutter/foundation.dart' show ValueListenable;
import 'package:material_ui/material_ui.dart';
import 'package:flutter/semantics.dart';
import 'package:flutter/services.dart';
import '../interfaces/controller.dart';
import '../model/rows.dart';
import '../model/system_reminders.dart';
import 'streaming_announcer.dart';
import '../l10n/strings.dart';
import '../model/state.dart';
import 'composer.dart';
import 'min_hit_target.dart';
import 'package:reev_design/reev_design.dart';
import 'gen_ui_card.dart';
import 'row_view.dart';
import 'task_list.dart';
import 'pane_header.dart';
import 'permission_dock.dart';
import 'question_dock.dart';
import 'subscription_error_panel.dart';
import 'timeline.dart';

/// Session screen, laid out like the original app: flat header, task list,
/// scrolling timeline, then the composer card. No blur layers.
class SessionPane extends StatelessWidget {
  const SessionPane({
    super.key,
    required this.controller,
    this.toolCardBuilder,
    this.markdownBuilder,
    this.host = const SessionPaneHost(),
    this.chipSource,
    this.mentionSource,
    this.slashSource,
    this.onWhiteboardMentionSelected,
    this.rowBuilder,
    this.revealRow,
    this.composerBuilder,
    this.statusPanelBuilder,
    this.topNoticeBuilder,
    this.emptyStateBuilder,
    this.showTaskList = true,
    this.embedded = false,
    this.headerStyle,
    this.genUiHost,
    this.genUiWorkspacePath,
    this.genUiSessionId,
    this.memoryKey,
    this.selectionActions,
  });
  final RowBuilder? rowBuilder;

  /// Find's scroll request: the row id to bring into view, read once per change.
  final ValueListenable<String?>? revealRow;

  /// Stable per-session identity for the timeline's reading position. The
  /// reference builds one from workspace::pane::session
  /// (chatSessionScrollMemory.ts @82a618d4); the host passes ours, because the
  /// pane state carries no session id. Null means the timeline always opens on
  /// the newest row, as it did before.
  final String? memoryKey;

  /// What a selection in the transcript can be turned into. Null leaves the
  /// platform selection menu in place; the pane owns no draft, so the host
  /// supplies this and decides where the reference lands.
  final TimelineSelectionActions? selectionActions;
  final ComposerBuilder? composerBuilder;

  /// Session status card above the composer dock (reference
  /// ConversationStatusPanel). The app supplies it so this package stays free
  /// of reev_timeline_rows; null renders nothing.
  final Widget? Function(BuildContext, SessionPaneState)? statusPanelBuilder;

  /// Shown in an empty timeline, above the empty label. The app supplies the
  /// session draft's suggested prompts here; null renders the label alone.
  final Widget? Function(BuildContext, SessionPaneState)? emptyStateBuilder;

  /// Notice above the conversation, below the header (reference puts the
  /// pending-command recovery banner in the conversation area). Null renders
  /// nothing.
  final Widget? Function(BuildContext, SessionPaneState)? topNoticeBuilder;
  final SessionPaneController controller;
  final ToolCardBuilder? toolCardBuilder;
  final MarkdownBuilder? markdownBuilder;
  final SessionPaneHost host;
  final ChipSource? chipSource;

  /// Set false when the shell owns the task chip/popover.
  final bool showTaskList;

  /// Embedded inside another surface (side-pane tab): no floating header,
  /// no safe-area inset (original SelectionSideChatPane hosts a bare
  /// SessionPane inside the pane's own tab chrome).
  final bool embedded;

  /// Optional restyle of the floating header (null = default look).
  final PaneHeaderStyle? headerStyle;

  /// Notice above the conversation, below the header. Null renders nothing.

  /// @ / # / $ mention provider (composer). Null: [chipSource] legacy panel.
  final ComposerMentionSource? mentionSource;

  /// `/` slash picker provider. Null disables the slash trigger.
  final ComposerSlashSource? slashSource;

  /// Whiteboard picks open the board in the host instead of adding a chip.
  final void Function(String boardId)? onWhiteboardMentionSelected;

  /// Gen-ui sandbox host + scope. Without these, ::visualize directives
  /// render as plain markdown (inert).
  final GenUiHost? genUiHost;
  final String? genUiWorkspacePath;
  final String? genUiSessionId;

  @override
  Widget build(BuildContext context) {
    return RowRenderContext(
      controller: controller,
      toolCardBuilder: toolCardBuilder,
      markdownBuilder: markdownBuilder,
      host: host,
      rowBuilder: rowBuilder,
      genUiHost: genUiHost,
      genUiWorkspacePath: genUiWorkspacePath,
      genUiSessionId: genUiSessionId,
      child: ValueListenableBuilder<SessionPaneState>(
        valueListenable: controller.state,
        builder: (context, st, _) => _Body(
            controller: controller,
            st: st,
            selectionActions: selectionActions,
            chipSource: chipSource,
            composerBuilder: composerBuilder,
            statusPanelBuilder: statusPanelBuilder,
            showTaskList: showTaskList,
            mentionSource: mentionSource,
            slashSource: slashSource,
            onWhiteboardMentionSelected: onWhiteboardMentionSelected,
            embedded: embedded,
            headerStyle: headerStyle,
            topNoticeBuilder: topNoticeBuilder,
            emptyStateBuilder: emptyStateBuilder,
            revealRow: revealRow,
            memoryKey: memoryKey),
      ),
    );
  }
}

class _Body extends StatefulWidget {
  const _Body(
      {required this.controller,
      required this.st,
      this.selectionActions,
      this.chipSource,
      this.composerBuilder,
      this.statusPanelBuilder,
      this.showTaskList = true,
      this.embedded = false,
      this.headerStyle,
      this.topNoticeBuilder,
      this.emptyStateBuilder,
      this.mentionSource,
      this.slashSource,
      this.onWhiteboardMentionSelected,
      this.revealRow,
      this.memoryKey});
  final bool showTaskList;
  final bool embedded;
  final PaneHeaderStyle? headerStyle;
  final Widget? Function(BuildContext, SessionPaneState)? topNoticeBuilder;
  final Widget? Function(BuildContext, SessionPaneState)? emptyStateBuilder;
  final ComposerBuilder? composerBuilder;
  final Widget? Function(BuildContext, SessionPaneState)? statusPanelBuilder;
  final ComposerMentionSource? mentionSource;
  final ComposerSlashSource? slashSource;
  final void Function(String boardId)? onWhiteboardMentionSelected;
  final ValueListenable<String?>? revealRow;
  final String? memoryKey;

  /// Passed through to the timeline: the pane renders the rows, the host owns
  /// the draft a selection lands in.
  final TimelineSelectionActions? selectionActions;
  final SessionPaneController controller;
  final SessionPaneState st;
  final ChipSource? chipSource;
  @override
  State<_Body> createState() => _BodyState();
}

class _BodyState extends State<_Body> {
  final _announcer = StreamingAnnouncer();

  static bool _streaming(SessionPaneState st) =>
      st.rows.any((r) => r is AssistantTextRow && r.streaming);
  static bool _toolFailed(ConversationRow r) =>
      r is ToolCallRow &&
      !r.running &&
      (r.payload['error'] != null ||
          r.payload['status'] == 'error' ||
          r.payload['status'] == 'failed');

  @override
  void didUpdateWidget(_Body old) {
    super.didUpdateWidget(old);
    final a = old.st, b = widget.st;
    final s = PaneStrings.of(context);
    final labels = {
      StreamPhase.started: s.t('a11yResponding'),
      StreamPhase.finished: s.t('a11yComplete'),
      StreamPhase.failed: s.t('a11yFailed'),
    };
    // Phases only, never the streamed text itself (screen readers would read every chunk).
    if (b.permission != null && a.permission == null) {
      SemanticsService.sendAnnouncement(
          View.of(context), s.t('permission'), Directionality.of(context),
          assertiveness: Assertiveness.assertive);
    } else if (b.banners
            .any((x) => x.isError && !a.banners.any((y) => y.id == x.id)) ||
        (b.rows.where(_toolFailed).length > a.rows.where(_toolFailed).length)) {
      _announcer.phase(context, StreamPhase.failed, labels: labels);
    } else if (!_streaming(a) && _streaming(b)) {
      _announcer.reset();
      _announcer.phase(context, StreamPhase.started, labels: labels);
    } else if (_streaming(a) && !_streaming(b)) {
      _announcer.phase(context, StreamPhase.finished, labels: labels);
    }
  }

  /// The retry notice, drawn as the transcript's tail slot rather than a row
  /// above the composer. Reference TurnChatLoadingSlot (ConversationTurnGroup
  /// .tsx:208-240 @82a618d4): the retry state takes the slot the working
  /// indicator would use, so it reads as part of the turn that is retrying and
  /// scrolls away with it. The label is the ported "Retrying 3 of 5"; the
  /// provider's HTTP status travels in the tooltip, never inline
  /// (chat-input-toolbar/display.tsx:172-181 @82a618d4 builds `retryTitle` and
  /// puts it on the element's title).
  Widget? _apiRetryLine(BuildContext context, PaneStrings s) {
    final retry = widget.st.apiRetry;
    if (retry == null) return null;
    final label = s.retrying(retry.attempt, retry.maxRetries);
    final title =
        retry.statusCode == null ? label : '$label · HTTP ${retry.statusCode}';
    return Padding(
      key: const Key('api-retry'),
      padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 4),
      child: Semantics(
        liveRegion: true,
        child: Align(
          alignment: AlignmentDirectional.centerStart,
          child: Tooltip(
            message: title,
            child: Text(
              label,
              style: TextStyle(
                  fontSize: 13, color: context.colors.foregroundSubtle),
            ),
          ),
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final st = widget.st;
    final c = widget.controller;
    // Null = nothing to show: no padding, no empty card (reference hides the
    // whole panel when the model has no live content).
    final statusPanel = widget.statusPanelBuilder?.call(context, st);
    final host = RowRenderContext.of(context).host;
    final notice = widget.topNoticeBuilder?.call(context, st);
    final headerH = widget.embedded
        ? 0.0
        : MediaQuery.viewPaddingOf(context).top + PaneHeader.stripHeight;
    return Scaffold(
      backgroundColor: context.colors.background,
      resizeToAvoidBottomInset: true,
      // The composer slot needs a CEILING, not a fixed height. This Column
      // gives every child unbounded main-axis height, so the composer block
      // cannot see the slot it is in: with the keyboard open in landscape the
      // body is 112 tall, the block still laid itself out at 143 and
      // overflowed by 31. Flexible is the wrong instrument here - it splits
      // the free space with the Expanded timeline (measured 56/56, overflow
      // 87) - so the ceiling comes from this Scaffold's body height, which
      // already has the keyboard inset taken out of it.
      body: LayoutBuilder(builder: (context, bodyCons) {
        final slotMax = bodyCons.maxHeight;
        return Column(children: [
          Expanded(
            child: Stack(children: [
              Semantics(
                  container: true,
                  sortKey: const OrdinalSortKey(1),
                  child: Column(children: [
                    // The chip is the header summary of the same plan the status
                    // panel now lists in full at the top; showing both repeats the
                    // task twice on one screen, so the panel wins when it exists.
                    if (st.tasks.isNotEmpty &&
                        widget.showTaskList &&
                        statusPanel == null) ...[
                      SizedBox(height: headerH),
                      Semantics(
                          container: true,
                          sortKey: const OrdinalSortKey(0.5),
                          child: TaskListPanel(tasks: st.tasks)),
                    ] else if (notice != null || statusPanel != null)
                      // Clear the floating header before the notice / status panel;
                      // each then takes its own height and the list starts below it.
                      SizedBox(height: headerH),
                    if (notice != null)
                      Padding(
                        padding:
                            const EdgeInsetsDirectional.fromSTEB(10, 0, 10, 4),
                        child: notice,
                      ),
                    // The status panel floats (below), not here: it used to be the
                    // first child of this column, which pushed the whole timeline
                    // down and made a 34dp capsule own a full row of the screen.
                    Expanded(
                      child: st.subscriptionError != null
                          // Reference SessionSubscriptionErrorPanel: a subscription
                          // that failed terminally replaces the conversation, so the
                          // user sees the error and a way back instead of a list
                          // that will never update.
                          ? SubscriptionErrorPanel(
                              key: const Key('subscription-error-panel'),
                              error: st.subscriptionError!,
                              onReconnect: c.reconnect,
                            )
                          : TimelineView(
                              memoryKey: widget.memoryKey,
                              selectionActions: widget.selectionActions,
                              // A turn in flight rings the jump button
                              // (report row 91).
                              running: st.capabilities.canStop,
                              trailing: _apiRetryLine(context, s),
                              // Rows as they will be read: engine system-reminder
                              // blocks hidden, a row that was only a block dropped.
                              revealRow: widget.revealRow,
                              emptyState:
                                  widget.emptyStateBuilder?.call(context, st),
                              // The reference's opening condition, and only
                              // that: a session that exists and has not received
                              // its first snapshot yet (SessionPane.tsx:4802,
                              // `sessionId !== null && snapshot === null`).
                              // `connecting` is exactly that - it is
                              // !conversationAcked(snapshot) with the error state
                              // excluded (state_session_controller.dart:1116,
                              // hub_boot.dart:28) - and the empty-timeline half
                              // is the empty branch this is handed to. A
                              // reconnect is not an opening and must not draw it.
                              opening: st.connecting,
                              rows: sanitizeRows(st.rows),
                              hasOlder: st.hasOlder,
                              onLoadOlder: c.loadOlder,
                              // Clears the floating header, then leaves the same 8
                              // below whatever sits under it that the task-chip
                              // branch uses. The old +37 was the chip's own height
                              // reserved on sessions that draw no chip: measured at
                              // 412x915 it put the first row 93px down the screen,
                              // and it is 64 now. A session with a chip is untouched.
                              padding: EdgeInsets.only(
                                  top: widget.embedded
                                      ? 8
                                      : ((notice != null || statusPanel != null)
                                          ? 8
                                          : ((st.tasks.isEmpty ||
                                                  !widget.showTaskList)
                                              ? headerH + 8
                                              : 8)),
                                  bottom: 8),
                            ),
                    ),
                  ])),
              // Scrolled content fades out under the floating header so text
              // never collides with the round buttons or the title.
              if (!widget.embedded)
                PositionedDirectional(
                  top: 0,
                  start: 0,
                  end: 0,
                  height: headerH,
                  child: IgnorePointer(
                    child: DecoratedBox(
                      decoration: BoxDecoration(
                        gradient: LinearGradient(
                          begin: AlignmentDirectional.topCenter,
                          end: AlignmentDirectional.bottomCenter,
                          colors: [
                            context.colors.background,
                            context.colors.background,
                            context.colors.background.withValues(alpha: 0),
                          ],
                          // Solid through the header strip, fading only at its
                          // very bottom so the tasks chip below the header is
                          // never washed out (user bug 8:27).
                          stops: const [0, 0.75, 1],
                        ),
                      ),
                    ),
                  ),
                ),
              // Floating header: content scrolls under the round buttons.
              if (!widget.embedded)
                PositionedDirectional(
                  top: 0,
                  start: 0,
                  end: 0,
                  child: Semantics(
                      container: true,
                      sortKey: const OrdinalSortKey(0),
                      child: PaneHeader(
                          title: st.title,
                          host: host,
                          busy: st.connecting,
                          style: widget.headerStyle)),
                ),
              // Reference ConversationStatusPanel.tsx:1975-2003 @82a618d4: the panel is
              // absolutely positioned at the conversation's top edge, right
              // aligned, over the timeline (`pointer-events-none absolute top-0
              // z-20 pt-4` + `inset-x-0 flex justify-end px-4`). In a
              // single-column phone layout it must stay clear of the floating
              // header, so it starts just under it.
              if (statusPanel != null)
                PositionedDirectional(
                  top: headerH + 4,
                  end: 10,
                  child: Semantics(
                      container: true,
                      sortKey: const OrdinalSortKey(0.75),
                      child: statusPanel),
                ),
            ]),
          ),
          if (st.connection != ConnectionStatus.online)
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 2),
              child: Semantics(
                key: const Key('connection-bar'),
                liveRegion: true,
                child: ReevBanner(
                  kind: st.connection == ConnectionStatus.offline
                      ? ReevBannerKind.warning
                      : ReevBannerKind.progress,
                  message: st.connection == ConnectionStatus.offline
                      ? s.t('offlineMsg')
                      : s.t('reconnectingMsg'),
                  action: st.connection == ConnectionStatus.offline
                      ? MinHitTarget(
                          child: TextButton(
                            key: const Key('reconnect'),
                            style: TextButton.styleFrom(
                                minimumSize: const Size(44, 44),
                                visualDensity: VisualDensity.compact),
                            onPressed: c.reconnect,
                            child: Text(s.t('reconnect')),
                          ),
                        )
                      : null,
                ),
              ),
            ),
          for (final b in st.banners)
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 2),
              child: Semantics(
                liveRegion: b.isError,
                child: ReevBanner(
                  key: Key('banner-${b.id}'),
                  kind: b.isError
                      ? ReevBannerKind.destructive
                      : ReevBannerKind.info,
                  message: b.message,
                  onDismiss: b.iconDismiss && b.dismissible
                      ? () => c.dismissBanner(b.id)
                      : null,
                  dismissTooltip:
                      b.iconDismiss && b.dismissible ? s.t('dismiss') : null,
                  action: (b.modelConfig ||
                          b.retryable ||
                          b.details != null ||
                          !b.iconDismiss)
                      ? Wrap(
                          alignment: WrapAlignment.end,
                          children: [
                            // Model-config error: the only fix is another model,
                            // so the banner offers the picker. The engine's own
                            // text stays above it (the reference banner hides the
                            // message for this code; the engine text is the
                            // instruction the user needs here).
                            if (b.modelConfig)
                              _BannerAction(
                                  key: Key('banner-model-${b.id}'),
                                  label:
                                      b.modelActionLabel ?? s.t('errSetModels'),
                                  onPressed: c.openModelPicker),
                            if (b.retryable)
                              _BannerAction(
                                  key: Key('banner-retry-${b.id}'),
                                  label: s.t('retry'),
                                  onPressed: c.retry),
                            if (b.details != null)
                              _BannerAction(
                                  key: Key('banner-copy-${b.id}'),
                                  label: s.t('copyDetails'),
                                  onPressed: () {
                                    Clipboard.setData(
                                        ClipboardData(text: b.details!));
                                    ScaffoldMessenger.maybeOf(context)
                                        ?.showSnackBar(SnackBar(
                                            content:
                                                Text(s.t('detailsCopied'))));
                                  }),
                            if (!b.iconDismiss)
                              _BannerAction(
                                  key: Key('banner-dismiss-${b.id}'),
                                  label: b.actionLabel ?? s.t('dismiss'),
                                  onPressed: () => c.dismissBanner(b.id)),
                          ],
                        )
                      : null,
                ),
              ),
            ),
          if (st.hookAdmission != null)
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 2),
              child: ReevBanner(
                key: const Key('workspace-hook-banner'),
                kind: ReevBannerKind.warning,
                message: s.hooksPending(st.hookAdmission!.pendingCount),
                action: Row(mainAxisSize: MainAxisSize.min, children: [
                  TextButton(
                    key: const Key('hook-review'),
                    style: TextButton.styleFrom(
                      minimumSize: const Size(44, 44),
                      tapTargetSize: MaterialTapTargetSize.padded,
                    ),
                    onPressed: c.reviewWorkspaceHooks,
                    child: Text(s.t('reviewHooks')),
                  ),
                  TextButton(
                    key: const Key('hook-dismiss'),
                    style: TextButton.styleFrom(
                      minimumSize: const Size(44, 44),
                      tapTargetSize: MaterialTapTargetSize.padded,
                    ),
                    onPressed: c.dismissWorkspaceHooks,
                    child: Text(s.t('dismiss')),
                  ),
                ]),
              ),
            ),
          if (st.quotaBanner != null)
            Padding(
              padding: const EdgeInsetsDirectional.fromSTEB(10, 2, 10, 4),
              child: Container(
                key: const Key('quota-banner'),
                padding:
                    const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
                decoration: BoxDecoration(
                  color: context.colors.card,
                  border: Border.all(color: context.colors.border),
                  borderRadius: BorderRadius.circular(12),
                ),
                child: Row(children: [
                  Icon(Icons.info_outline,
                      size: 16, color: context.colors.foreground),
                  const SizedBox(width: 8),
                  Expanded(
                    child: Text(st.quotaBanner!.message,
                        style: TextStyle(
                            fontSize: 12.5, color: context.colors.foreground)),
                  ),
                  if (st.quotaBanner!.actionLabel != null)
                    Padding(
                      padding: const EdgeInsetsDirectional.only(start: 8),
                      child: FilledButton.icon(
                        key: const Key('quota-banner-action'),
                        style: FilledButton.styleFrom(
                          minimumSize: const Size(44, 44),
                          tapTargetSize: MaterialTapTargetSize.padded,
                        ),
                        onPressed: c.quotaBannerAction,
                        icon:
                            const Icon(Icons.rocket_launch_outlined, size: 16),
                        label: Text(st.quotaBanner!.actionLabel!),
                      ),
                    ),
                  if (st.quotaBanner!.dismissible)
                    IconButton(
                      key: const Key('quota-banner-dismiss'),
                      tooltip: s.t('dismiss'),
                      onPressed: c.dismissQuotaBanner,
                      icon: Icon(Icons.close,
                          size: 16, color: context.colors.foregroundSubtle),
                    ),
                ]),
              ),
            ),
          if (st.queuePaused)
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 2),
              child: Semantics(
                  key: const Key('queue-paused-banner'),
                  container: true,
                  liveRegion: true,
                  child: ReevBanner(
                    kind: ReevBannerKind.warning,
                    message: s.t('queuePaused'),
                    action: MinHitTarget(
                        child: TextButton(
                      key: const Key('queue-resume'),
                      style: TextButton.styleFrom(
                          minimumSize: const Size(44, 44),
                          visualDensity: VisualDensity.compact),
                      onPressed: c.resumeQueue,
                      child: Text(s.t('resume')),
                    )),
                  )),
            ),
          if (st.permission != null)
            PermissionDock(
              key: ValueKey('perm-${st.permission!.id}'),
              prompt: st.permission!,
              onAnswer: (o, text) =>
                  c.answerPermission(st.permission!.id, o, text: text),
            )
          else if (st.question != null)
            QuestionDock(
              key: ValueKey('q-${st.question!.id}'),
              prompt: st.question!,
              onAnswer: (a) => c.answerQuestion(st.question!.id, a),
              // Dismiss declines the request itself, from any question.
              onDismiss: () => c.answerQuestion(
                  st.question!.id, const <QuestionAnswer>[],
                  decline: true),
            )
          else if (widget.composerBuilder != null)
            ConstrainedBox(
                constraints: BoxConstraints(maxHeight: slotMax),
                child: widget.composerBuilder!(
                    context,
                    ComposerSlot(
                        state: st,
                        controller: c,
                        chipSource: widget.chipSource,
                        mentionSource: widget.mentionSource,
                        slashSource: widget.slashSource,
                        onWhiteboardMentionSelected:
                            widget.onWhiteboardMentionSelected)))
          else
            Composer(
              enabled: st.capabilities.canSend,
              running: st.capabilities.canStop,
              mode: st.mode,
              modelLabel: st.modelLabel,
              contextUsage: st.contextUsage,
              chipSource: widget.chipSource,
              mentionSource: widget.mentionSource,
              slashSource: widget.slashSource,
              onWhiteboardMentionSelected: widget.onWhiteboardMentionSelected,
              onPickAttachments: c.pickAttachments,
              onRetryAttachment: c.retryAttachment,
              onSend: c.sendText,
              onStop: c.stop,
              onModeChanged: c.setMode,
            ),
        ]);
      }),
    );
  }
}

/// 44px text action used inside banners.
class _BannerAction extends StatelessWidget {
  const _BannerAction(
      {super.key, required this.label, required this.onPressed});
  final String label;
  final VoidCallback onPressed;
  @override
  Widget build(BuildContext context) => MinHitTarget(
        child: TextButton(
          style: TextButton.styleFrom(
              minimumSize: const Size(44, 44),
              visualDensity: VisualDensity.compact),
          onPressed: onPressed,
          child: Text(label),
        ),
      );
}
