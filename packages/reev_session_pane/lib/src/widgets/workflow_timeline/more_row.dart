import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../../logic/roster_model.dart';
import '../../l10n/strings.dart';
import 'agent_pill.dart';
import 'lucide_icons.dart';
import 'roster_parts.dart';

/// The "n more" row (WorkflowMoreRow): the sixth pill of a roster station on
/// the card — a stack of up to three faces (the most pressing of the rest),
/// the count, a red `✕ n` when failures hide in the rest, and the arrow in
/// the tail. It is a door, not a status: tap opens the run pane at this
/// station. The `door` form (side pane) folds in place with a chevron.
class WorkflowMoreRow extends StatefulWidget {
  const WorkflowMoreRow({
    super.key,
    required this.more,
    this.enterDelayMs,
    this.onOpen,
    this.door,
  });

  final RosterMore more;
  final int? enterDelayMs;
  final VoidCallback? onOpen;

  /// The side-pane door: open state plus the tally of the rest (shown while
  /// closed, moved into the list's group header while open).
  final ({bool open, RosterCounts tally})? door;

  @override
  State<WorkflowMoreRow> createState() => _WorkflowMoreRowState();
}

class _WorkflowMoreRowState extends State<WorkflowMoreRow> {
  bool _hover = false;

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final c = context.colors;
    final type = context.typography;
    final door = widget.door;
    final count = widget.more.count;
    final label =
        s.tf('chatToolCallWorkflowTimelineRosterMore', {'count': '$count'});
    final title = door == null
        ? s.wfRosterMoreTitle(count)
        : door.open
            ? s.wfRosterDoorFold(count)
            : s.wfRosterDoorList(count);

    Widget row = Container(
      height: 32,
      padding: const EdgeInsets.only(left: 8, right: 10),
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(999),
        color: door?.open == true
            ? c.surfaceHover
            : (_hover && widget.onOpen != null ? c.surfaceHover : c.surface),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          // The deck: the rest's most pressing faces, overlapping.
          // INFERRED overlap (wf-more-deck CSS is not in the export): each
          // face slides 7px over the previous.
          SizedBox(
            width: widget.more.deck.length * 9.0 + 7,
            height: 16,
            child: Stack(
              children: [
                for (var i = 0; i < widget.more.deck.length; i++)
                  Positioned(
                    left: i * 9.0,
                    child: LaneGlyph(
                      laneClass: widget.more.deck[i].laneClass,
                      name: widget.more.deck[i].runtimeName ?? '',
                      avatarIndex: widget.more.deck[i].avatarIndex,
                      status: widget.more.deck[i].status,
                      size: 16,
                    ),
                  ),
              ],
            ),
          ),
          const SizedBox(width: 8),
          Flexible(
            child: Text(
              label,
              overflow: TextOverflow.ellipsis,
              maxLines: 1,
              style: type.sm.copyWith(
                color: door?.open == true ? c.foreground : c.foregroundSubtle,
              ),
            ),
          ),
          if (door != null && !door.open) ...[
            const SizedBox(width: 2),
            RosterTally(counts: door.tally),
          ],
          if (door == null && widget.more.failed > 0) ...[
            const SizedBox(width: 6),
            Tooltip(
              message: s.tf('chatToolCallWorkflowTimelineRosterFailed',
                  {'count': '${widget.more.failed}'}),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  LucideIcon(LucideGlyph.circleX,
                      size: 10, color: c.destructive),
                  const SizedBox(width: 3),
                  Text(
                    '${widget.more.failed}',
                    style: type.monoBase.copyWith(
                      fontSize: type.xs.fontSize,
                      fontWeight: FontWeight.w500,
                      color: c.destructive,
                    ),
                  ),
                ],
              ),
            ),
          ],
          const SizedBox(width: 4),
          SizedBox(
            width: 14,
            height: 14,
            child: door == null
                ? LucideIcon(LucideGlyph.arrowUpRight,
                    size: 14, color: c.foregroundSubtlest)
                : AnimatedRotation(
                    turns: door.open ? 0.5 : 0,
                    duration: const Duration(milliseconds: 160),
                    child: LucideIcon(LucideGlyph.chevronDown,
                        size: 14, color: c.foregroundSubtlest),
                  ),
          ),
        ],
      ),
    );

    final delay = widget.enterDelayMs ?? 0;
    if (delay > 0) {
      row = TweenAnimationBuilder<double>(
        tween: Tween(begin: 0, end: 1),
        duration: Duration(milliseconds: 160 + delay),
        curve: Interval(delay / (160 + delay), 1, curve: Curves.easeOut),
        builder: (context, v, child) => Opacity(
          opacity: v,
          child:
              Transform.translate(offset: Offset(0, 4 * (1 - v)), child: child),
        ),
        child: row,
      );
    }

    row = Tooltip(message: title, child: row);
    if (widget.onOpen == null) return row;
    return MouseRegion(
      onEnter: (_) => setState(() => _hover = true),
      onExit: (_) => setState(() => _hover = false),
      child: GestureDetector(
        onTap: widget.onOpen,
        child: Semantics(
          button: true,
          label: title,
          expanded: door?.open,
          child: row,
        ),
      ),
    );
  }
}
