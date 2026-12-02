import 'package:material_ui/material_ui.dart';
import '../l10n/strings.dart';
import 'package:reev_design/reev_design.dart';
import '../model/state.dart';
import 'pane_glass.dart';
import 'bidi.dart';

/// Task list (settled decision R4: titles wrap, never ellipsize).
///
/// Takes NO layout space. Place it in a Stack under the header (the pane does
/// this). Collapsed: a small glass chip tucked at the end edge with the
/// progress ("2/5"). Tap: expands into a compact card with the original's
/// status rows (check / arrow / circle icon, completed rows struck through
/// and dimmed). The card is capped at [maxHeightFraction] of the screen and
/// scrolls inside, so it can never push the composer off screen.
class TaskListPanel extends StatefulWidget {
  const TaskListPanel({super.key, required this.tasks, this.maxHeightFraction = 0.4});
  final List<TaskItem> tasks;
  final double maxHeightFraction;
  @override
  State<TaskListPanel> createState() => _TaskListPanelState();
}

class _TaskListPanelState extends State<TaskListPanel> {
  bool _open = false;

  @override
  Widget build(BuildContext context) {
    if (widget.tasks.isEmpty) return const SizedBox.shrink();
    final s = PaneStrings.of(context);
    final c = context.colors;
    final done = widget.tasks.where((t) => t.status == TaskStatus.done).length;
    final count = '$done/${widget.tasks.length}';
    final maxH = MediaQuery.sizeOf(context).height * widget.maxHeightFraction;
    return Align(
      alignment: AlignmentDirectional.topEnd,
      heightFactor: 1,
      child: AnimatedSize(
        duration: const Duration(milliseconds: 160),
        alignment: AlignmentDirectional.topEnd,
        child: _open
            ? ConstrainedBox(
                constraints: BoxConstraints(maxWidth: 340, maxHeight: maxH),
                child: PaneCard(
                  key: const Key('glass-tasks'),
                  radius: 16,
                  padding: EdgeInsets.zero,
                  child: Material(
                    type: MaterialType.transparency,
                    child: Column(mainAxisSize: MainAxisSize.min, children: [
                      InkWell(
                        key: const Key('tasks-toggle'),
                        onTap: () => setState(() => _open = false),
                        child: ConstrainedBox(
                          constraints: const BoxConstraints(minHeight: 44),
                          child: Padding(
                            padding: const EdgeInsetsDirectional.fromSTEB(14, 0, 12, 0),
                            child: Row(children: [
                              Text(s.t('tasks'), style: TextStyle(fontSize: 13, color: c.foregroundSubtle)),
                              const SizedBox(width: 6),
                              Text(count, style: TextStyle(fontSize: 12, color: c.foregroundSubtlest)),
                              const Spacer(),
                              Semantics(
                                  label: s.t('collapse'),
                                  child: Icon(Icons.expand_less, size: 16, color: c.foregroundSubtle)),
                            ]),
                          ),
                        ),
                      ),
                      Flexible(
                        child: ListView(
                          key: const Key('tasks-list'),
                          shrinkWrap: true,
                          padding: const EdgeInsetsDirectional.fromSTEB(6, 0, 6, 8),
                          children: [for (final t in widget.tasks) _TaskRow(item: t)],
                        ),
                      ),
                    ]),
                  ),
                ),
              )
            : Padding(
                padding: const EdgeInsets.only(top: 0),
                child: Tooltip(
                  message: '${s.t('tasks')} ${s.ofDone(done, widget.tasks.length)}',
                  child: InkResponse(
                    key: const Key('tasks-toggle'),
                    onTap: () => setState(() => _open = true),
                    radius: 22,
                    child: SizedBox(
                      height: 44,
                      child: Center(
                        widthFactor: 1,
                        child: Container(
                          key: const Key('tasks-chip'),
                          height: 32,
                          padding: const EdgeInsets.symmetric(horizontal: 11),
                          decoration: BoxDecoration(
                            borderRadius: BorderRadius.circular(16),
                            color: const Color(0x9E161616),
                            border: Border.all(color: const Color(0x0DFFFFFF)),
                          ),
                          child: Row(mainAxisSize: MainAxisSize.min, children: [
                            Icon(Icons.checklist, size: 15, color: c.foregroundSubtle),
                            const SizedBox(width: 6),
                            Text(count,
                                style: TextStyle(fontSize: 12, color: c.foreground, fontFeatures: const [FontFeature.tabularFigures()])),
                          ]),
                        ),
                      ),
                    ),
                  ),
                ),
              ),
      ),
    );
  }
}

class _TaskRow extends StatelessWidget {
  const _TaskRow({required this.item});
  final TaskItem item;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final (icon, color) = switch (item.status) {
      TaskStatus.done => (Icons.check_circle_outline, c.success),
      TaskStatus.inProgress => (Icons.arrow_forward, c.foreground),
      TaskStatus.pending => (Icons.circle_outlined, c.foregroundSubtlest),
    };
    final isDone = item.status == TaskStatus.done;
    // The title wraps fully (R4).
    return ConstrainedBox(
      constraints: const BoxConstraints(minHeight: 32),
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 6),
        child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Padding(padding: const EdgeInsets.only(top: 3), child: Icon(icon, size: 14, color: color)),
          const SizedBox(width: 8),
          Expanded(
            child: AutoDirText(item.title,
                style: TextStyle(
                  fontSize: 13,
                  height: 1.4,
                  color: isDone ? c.foregroundSubtlest : c.foreground,
                  decoration: isDone ? TextDecoration.lineThrough : null,
                )),
          ),
        ]),
      ),
    );
  }
}
