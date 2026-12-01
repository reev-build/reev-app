import 'package:material_ui/material_ui.dart';
import '../interfaces/controller.dart';
import '../l10n/strings.dart';
import '../model/state.dart';
import 'composer.dart';
import 'package:reev_design/reev_design.dart';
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
    this.rowBuilder,
    this.composerBuilder,
    this.showTaskList = true,
  });
  final RowBuilder? rowBuilder;
  final ComposerBuilder? composerBuilder;
  final SessionPaneController controller;
  final ToolCardBuilder? toolCardBuilder;
  final MarkdownBuilder? markdownBuilder;
  final SessionPaneHost host;
  final ChipSource? chipSource;

  /// Set false when the shell owns the task chip/popover.
  final bool showTaskList;

  @override
  Widget build(BuildContext context) {
    return RowRenderContext(
      controller: controller,
      toolCardBuilder: toolCardBuilder,
      markdownBuilder: markdownBuilder,
      host: host,
      rowBuilder: rowBuilder,
      child: ValueListenableBuilder<SessionPaneState>(
        valueListenable: controller.state,
        builder: (context, st, _) =>
            _Body(controller: controller, st: st, chipSource: chipSource, composerBuilder: composerBuilder, showTaskList: showTaskList),
      ),
    );
  }
}

class _Body extends StatefulWidget {
  const _Body({required this.controller, required this.st, this.chipSource, this.composerBuilder, this.showTaskList = true});
  final bool showTaskList;
  final ComposerBuilder? composerBuilder;
  final SessionPaneController controller;
  final SessionPaneState st;
  final ChipSource? chipSource;
  @override
  State<_Body> createState() => _BodyState();
}

class _BodyState extends State<_Body> {

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final st = widget.st;
    final c = widget.controller;
    final host = RowRenderContext.of(context).host;
    final headerH = MediaQuery.viewPaddingOf(context).top + PaneHeader.stripHeight;
    return Scaffold(
      backgroundColor: context.colors.background,
      resizeToAvoidBottomInset: true,
      body: Column(children: [
        Expanded(
          child: Stack(children: [
            Column(children: [
              if (st.tasks.isNotEmpty && widget.showTaskList) ...[
                SizedBox(height: headerH),
                TaskListPanel(tasks: st.tasks),
              ],
              Expanded(
                child: TimelineView(
                  rows: st.rows,
                  hasOlder: st.hasOlder,
                  onLoadOlder: c.loadOlder,
                  padding: EdgeInsets.only(top: (st.tasks.isEmpty || !widget.showTaskList) ? headerH + 37 : 8, bottom: 8),
                ),
              ),
            ]),
            // Scrolled content fades out under the floating header so text
            // never collides with the round buttons or the title.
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
            PositionedDirectional(
              top: 0,
              start: 0,
              end: 0,
              child: PaneHeader(title: st.title, host: host, busy: st.connecting),
            ),
          ]),
        ),
        for (final b in st.banners)
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 2),
            child: ReevBanner(
              key: Key('banner-${b.id}'),
              kind: b.isError ? ReevBannerKind.destructive : ReevBannerKind.info,
              message: b.message,
              action: TextButton(
                  onPressed: () => c.dismissBanner(b.id),
                  child: Text(b.actionLabel ?? s.t('dismiss'))),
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
                      visualDensity: VisualDensity.compact),
                  onPressed: c.reviewWorkspaceHooks,
                  child: Text(s.t('reviewHooks')),
                ),
                TextButton(
                  key: const Key('hook-dismiss'),
                  style: TextButton.styleFrom(
                      minimumSize: const Size(44, 44),
                      visualDensity: VisualDensity.compact),
                  onPressed: c.dismissWorkspaceHooks,
                  child: Text(s.t('dismiss')),
                ),
              ]),
            ),
          ),
        if (st.permission != null)
          PermissionDock(
            key: ValueKey('perm-${st.permission!.id}'),
            prompt: st.permission!,
            onAnswer: (o, text) => c.answerPermission(st.permission!.id, o, text: text),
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
                  chipSource: widget.chipSource))
        else
        Composer(
          enabled: st.capabilities.canSend,
          running: st.capabilities.canStop,
          mode: st.mode,
          modelLabel: st.modelLabel,
          contextUsage: st.contextUsage,
          chipSource: widget.chipSource,
          onSend: c.sendText,
          onStop: c.stop,
          onModeChanged: c.setMode,
        ),
      ]),
    );
  }
}
