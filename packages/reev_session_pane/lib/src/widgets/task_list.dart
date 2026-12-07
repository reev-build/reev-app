import 'package:material_ui/material_ui.dart';
import '../l10n/strings.dart';
import 'package:reev_design/reev_design.dart';
import '../model/state.dart';
import 'pane_glass.dart';

/// Task list (user ruling 8:17, matched to the original TodoPanel.tsx):
/// the default state is a compact, content-width chip tucked to the leading
/// side under the header — status icon + active task title + done/total count
/// + chevron — that does NOT take layout space beyond its own row. Tapping it
/// expands the list in place, below the chip, and it stays expanded while the
/// transcript scrolls and new rows arrive (reference TodoPanel.tsx:51,85
/// @82a618d4: `const [isOpen, setIsOpen] = useState(false)` on an inline
/// `Plan`, not a popup). The list shows only the incomplete tasks (the
/// original filters completed steps out). The panel hides entirely once every
/// task is done (original behaviour). Titles in the list always wrap, never
/// ellipsize (settled decision R4); the chip title truncates like the
/// original collapsed header.
class TaskListPanel extends StatefulWidget {
  const TaskListPanel(
      {super.key,
      required this.tasks,
      this.streaming = false,
      this.maxHeightFraction = 0.4});
  final List<TaskItem> tasks;

  /// True while the turn is running: shows the spinner in place of the list
  /// icon (original LoaderIcon behaviour). Wired when the pane state carries
  /// a streaming signal.
  final bool streaming;
  final double maxHeightFraction;

  @override
  State<TaskListPanel> createState() => _TaskListPanelState();
}

class _TaskListPanelState extends State<TaskListPanel> {
  /// Expanded in place, like the reference's Plan. State lives here, not in a
  /// popup route, so scrolling the transcript or a new row arriving cannot
  /// close it; only the chip toggles it.
  bool _open = false;

  @override
  Widget build(BuildContext context) {
    final tasks = widget.tasks;
    final streaming = widget.streaming;
    final maxHeightFraction = widget.maxHeightFraction;
    final visible = tasks.where((t) => t.status != TaskStatus.done).toList();
    if (visible.isEmpty) return const SizedBox.shrink();
    final s = PaneStrings.of(context);
    final colors = context.colors;
    final done = tasks.length - visible.length;
    final active = tasks.firstWhere((t) => t.status == TaskStatus.inProgress,
        orElse: () => visible.first);
    final type = context.typography;
    final countStyle = type.caption.copyWith(color: colors.foregroundSubtle);
    final screenW = MediaQuery.sizeOf(context).width;

    final chip = ConstrainedBox(
      constraints: BoxConstraints(maxWidth: screenW * 0.78, minHeight: 44),
      child: PaneCard(
        key: const Key('glass-tasks'),
        padding: const EdgeInsetsDirectional.fromSTEB(12, 0, 4, 0),
        child: Row(mainAxisSize: MainAxisSize.min, children: [
          if (streaming)
            const SizedBox(
                width: 16,
                height: 16,
                child: CircularProgressIndicator(strokeWidth: 2))
          else
            Icon(Icons.checklist, size: 18, color: colors.foreground),
          const SizedBox(width: 8),
          Flexible(
            child: BidiText(active.title,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: type.base.copyWith(
                    fontWeight: FontWeight.w500, color: colors.foreground)),
          ),
          const SizedBox(width: 8),
          Text('$done/${tasks.length}',
              key: const Key('tasks-count'), style: countStyle),
          const SizedBox(width: 4),
          Icon(_open ? Icons.unfold_less : Icons.unfold_more,
              size: 18, color: colors.foregroundSubtle),
          const SizedBox(width: 8),
        ]),
      ),
    );

    return Align(
      alignment: AlignmentDirectional.centerStart,
      child: Padding(
        padding: const EdgeInsetsDirectional.fromSTEB(10, 4, 10, 0),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Semantics(
              button: true,
              expanded: _open,
              label: '${s.t('tasks')} $done/${tasks.length}',
              child: Tooltip(
                message: s.t(_open ? 'collapse' : 'showAll'),
                child: InkWell(
                  key: const Key('tasks-toggle'),
                  onTap: () => setState(() => _open = !_open),
                  child: chip,
                ),
              ),
            ),
            if (_open)
              Padding(
                padding: const EdgeInsetsDirectional.only(top: 6),
                child: _TaskListBody(
                  tasks: visible,
                  done: done,
                  total: tasks.length,
                  maxHeight:
                      MediaQuery.sizeOf(context).height * maxHeightFraction,
                ),
              ),
          ],
        ),
      ),
    );
  }
}

class _TaskListBody extends StatelessWidget {
  const _TaskListBody(
      {required this.tasks,
      required this.done,
      required this.total,
      required this.maxHeight});
  final List<TaskItem> tasks;
  final int done;
  final int total;
  final double maxHeight;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final type = context.typography;
    final s = PaneStrings.of(context);
    return Container(
      constraints: BoxConstraints(maxHeight: maxHeight),
      decoration: BoxDecoration(
        color: colors.popover,
        borderRadius: context.shape.xlRadius,
        border: Border.all(color: colors.popoverBorder),
      ),
      child: SingleChildScrollView(
        key: const Key('tasks-list'),
        padding: const EdgeInsets.all(8),
        child: Column(mainAxisSize: MainAxisSize.min, children: [
          Padding(
            padding: const EdgeInsetsDirectional.fromSTEB(8, 4, 8, 8),
            child: Row(children: [
              Icon(Icons.checklist, size: 18, color: colors.foreground),
              const SizedBox(width: 8),
              Expanded(
                child: BidiText(s.t('tasks'),
                    style: type.base.copyWith(
                        fontWeight: FontWeight.w500, color: colors.foreground)),
              ),
              Text('$done/$total',
                  style: type.caption.copyWith(color: colors.foregroundSubtle)),
            ]),
          ),
          for (final t in tasks) _TaskRow(item: t),
        ]),
      ),
    );
  }
}

class _TaskRow extends StatelessWidget {
  const _TaskRow({required this.item});
  final TaskItem item;
  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final type = context.typography;
    final (icon, color) = switch (item.status) {
      TaskStatus.inProgress => (Icons.timelapse, colors.foreground),
      TaskStatus.pending => (
          Icons.radio_button_unchecked,
          colors.foregroundSubtle
        ),
      TaskStatus.done => (Icons.check_circle, colors.success),
    };
    // Full text, always wraps (R4); completed rows are filtered out by the panel.
    return Padding(
      padding:
          const EdgeInsetsDirectional.symmetric(horizontal: 8, vertical: 6),
      child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Padding(
          padding: const EdgeInsets.only(top: 1),
          child: Icon(icon, size: 16, color: color),
        ),
        const SizedBox(width: 10),
        Expanded(
          child: BidiText(item.title,
              style: type.base.copyWith(
                  color: item.status == TaskStatus.inProgress
                      ? colors.foreground
                      : colors.foregroundSubtle)),
        ),
      ]),
    );
  }
}
