import 'package:material_ui/material_ui.dart';
import 'package:flutter/semantics.dart';
import 'package:flutter/services.dart';
import '../interfaces/controller.dart';
import '../model/rows.dart';
import 'streaming_announcer.dart';
import 'min_hit_target.dart';
import '../l10n/strings.dart';
import '../model/state.dart';
import 'composer.dart';
import 'package:reev_design/reev_design.dart';
import 'gen_ui_card.dart';
import 'row_view.dart';
import 'task_list.dart';
import 'pane_header.dart';
import 'permission_dock.dart';
import 'question_dock.dart';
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
    this.composerBuilder,
    this.showTaskList = true,
    this.genUiHost,
    this.genUiWorkspacePath,
    this.genUiSessionId,
  });

  /// Set false when the shell owns the task chip/popover.
  final bool showTaskList;
  final RowBuilder? rowBuilder;
  final ComposerBuilder? composerBuilder;
  final SessionPaneController controller;
  final ToolCardBuilder? toolCardBuilder;
  final MarkdownBuilder? markdownBuilder;
  final SessionPaneHost host;
  final ChipSource? chipSource;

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
            chipSource: chipSource,
            mentionSource: mentionSource,
            slashSource: slashSource,
            onWhiteboardMentionSelected: onWhiteboardMentionSelected,
            composerBuilder: composerBuilder,
            showTaskList: showTaskList),
      ),
    );
  }
}

class _Body extends StatefulWidget {
  const _Body(
      {required this.controller,
      required this.st,
      this.chipSource,
      this.mentionSource,
      this.slashSource,
      this.onWhiteboardMentionSelected,
      this.composerBuilder,
      this.showTaskList = true});
  final ComposerBuilder? composerBuilder;
  final bool showTaskList;
  final ComposerMentionSource? mentionSource;
  final ComposerSlashSource? slashSource;
  final void Function(String boardId)? onWhiteboardMentionSelected;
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
  // Real ToolCallRow payload: payload['error'] or status error/failed.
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
    // Phases only, never the streamed text itself.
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

  Future<void> _pickMode(BuildContext context) async {
    final s = PaneStrings.of(context);
    final st = widget.st;
    final m = await showModalBottomSheet<ApprovalMode>(
      context: context,
      builder: (c) => SafeArea(
        child: Padding(
          padding: const EdgeInsets.fromLTRB(16, 8, 16, 16),
          child: ReevPillList(children: [
            for (final m in ApprovalMode.values)
              KeyedSubtree(
                key: Key('mode-${m.name}'),
                child: ReevPillRow(
                  title: s.t(m.name),
                  selected: m == st.mode,
                  trailing: m == st.mode ? const Icon(Icons.check) : null,
                  onTap: () => Navigator.pop(c, m),
                ),
              ),
          ]),
        ),
      ),
    );
    if (m != null) await widget.controller.setMode(m);
  }

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final st = widget.st;
    final c = widget.controller;
    final host = RowRenderContext.of(context).host;
    final headerH =
        MediaQuery.viewPaddingOf(context).top + PaneHeader.stripHeight;
    return Scaffold(
      backgroundColor: context.colors.background,
      resizeToAvoidBottomInset: true,
      body: Column(children: [
        Expanded(
          child: Stack(children: [
            Semantics(
                container: true,
                sortKey: const OrdinalSortKey(1),
                child: Column(children: [
                  Expanded(
                    child: TimelineView(
                      rows: st.rows,
                      hasOlder: st.hasOlder,
                      onLoadOlder: c.loadOlder,
                      padding: EdgeInsets.only(top: headerH + 37, bottom: 8),
                    ),
                  ),
                ])),
            // Task list floats under the header (chip when collapsed): no layout space.
            if (st.tasks.isNotEmpty && widget.showTaskList)
              PositionedDirectional(
                top: headerH - 4,
                start: 8,
                end: 8,
                child: Semantics(
                    container: true,
                    sortKey: const OrdinalSortKey(0.5),
                    child: TaskListPanel(tasks: st.tasks)),
              ),
            // Scrim: transcript text fades out under the title instead of colliding with it.
            PositionedDirectional(
              top: 0,
              start: 0,
              end: 0,
              height: headerH + 10,
              child: IgnorePointer(
                child: DecoratedBox(
                  decoration: BoxDecoration(
                    gradient: LinearGradient(
                      begin: Alignment.topCenter,
                      end: Alignment.bottomCenter,
                      stops: const [0, 0.78, 1],
                      colors: [
                        context.colors.background,
                        context.colors.background,
                        context.colors.background.withValues(alpha: 0),
                      ],
                    ),
                  ),
                ),
              ),
            ),
            // Floating header: content scrolls under the round buttons.
            PositionedDirectional(
              top: 0,
              start: 0,
              end: 0,
              child: Semantics(
                  container: true,
                  sortKey: const OrdinalSortKey(0),
                  child: PaneHeader(
                      title: st.title, host: host, busy: st.connecting)),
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
                action: Wrap(
                  alignment: WrapAlignment.end,
                  children: [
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
                            Clipboard.setData(ClipboardData(text: b.details!));
                            ScaffoldMessenger.maybeOf(context)?.showSnackBar(
                                SnackBar(content: Text(s.t('detailsCopied'))));
                          }),
                    _BannerAction(
                        key: Key('banner-dismiss-${b.id}'),
                        label: b.actionLabel ?? s.t('dismiss'),
                        onPressed: () => c.dismissBanner(b.id)),
                  ],
                ),
              ),
            ),
          ),
        if (st.apiRetry != null)
          Padding(
            key: const Key('api-retry'),
            padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 4),
            child: Semantics(
              liveRegion: true,
              child: Align(
                alignment: AlignmentDirectional.centerStart,
                child: Text(
                  s.retrying(st.apiRetry!.attempt, st.apiRetry!.maxRetries),
                  style: TextStyle(
                      fontSize: 13, color: context.colors.foregroundSubtle),
                ),
              ),
            ),
          ),
        if (st.queuePaused)
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 2),
            child: Semantics(
                key: const Key('queue-paused-banner'),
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
          )
        else if (widget.composerBuilder != null)
          widget.composerBuilder!(
              context,
              ComposerSlot(
                  state: st,
                  controller: c,
                  chipSource: widget.chipSource,
                  mentionSource: widget.mentionSource,
                  slashSource: widget.slashSource,
                  onWhiteboardMentionSelected:
                      widget.onWhiteboardMentionSelected,
                  openModePicker: () => _pickMode(context)))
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
            onModeTap: () => _pickMode(context),
          ),
      ]),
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
