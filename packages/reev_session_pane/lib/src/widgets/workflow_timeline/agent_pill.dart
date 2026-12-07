import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../../logic/workflow_graph.dart';
import '../../l10n/strings.dart';
import 'agent_face.dart';
import 'lucide_icons.dart';

/// Lane glyph (LaneGlyph): the agent lane is the tile face (index sets the
/// colour, status the expression); workspace and unresolved lanes are icons.
class LaneGlyph extends StatelessWidget {
  const LaneGlyph({
    super.key,
    required this.laneClass,
    required this.name,
    this.avatarIndex,
    this.status,
    this.size = 16,
    this.color,
  });

  final LaneClass laneClass;
  final String name;
  final int? avatarIndex;
  final StepRunStatus? status;
  final double size;
  final Color? color;

  @override
  Widget build(BuildContext context) {
    if (laneClass == LaneClass.agent) {
      return WorkflowAgentFace(
        name: name,
        status: status,
        avatarIndex: avatarIndex,
        size: size,
      );
    }
    return LucideIcon(
      laneClass == LaneClass.workspace
          ? LucideGlyph.terminal
          : LucideGlyph.circleHelp,
      size: size,
      color: color ?? context.colors.foregroundSubtle,
    );
  }
}

/// The status mark (PillStatusMark): spinner / check / x; `pending` and
/// undefined have no mark (invariant: pending looks exactly like no status).
class PillStatusMark extends StatelessWidget {
  const PillStatusMark({super.key, required this.status});

  final StepRunStatus? status;

  @override
  Widget build(BuildContext context) {
    final status = this.status;
    if (status == null || status == StepRunStatus.pending) {
      return const SizedBox.shrink();
    }
    final s = PaneStrings.of(context);
    final label = switch (status) {
      StepRunStatus.done => s.tf('chatToolCallWorkflowGraphStatusDone'),
      StepRunStatus.running => s.tf('chatToolCallWorkflowGraphStatusRunning'),
      StepRunStatus.failed => s.tf('chatToolCallWorkflowGraphStatusFailed'),
      StepRunStatus.pending => '',
    };
    // The running ring is neutral, so an ordinary load never reads as a
    // warning.
    final color = switch (status) {
      StepRunStatus.failed => context.colors.destructive,
      _ => context.colors.foregroundSubtle,
    };
    return Tooltip(
      message: label,
      child: Semantics(
        label: label,
        child: switch (status) {
          StepRunStatus.running => SpinningLoader(size: 14, color: color),
          StepRunStatus.done =>
            LucideIcon(LucideGlyph.circleCheck, size: 14, color: color),
          _ => LucideIcon(LucideGlyph.circleX, size: 14, color: color),
        },
      ),
    );
  }
}

/// Wiring of an openable pill: the whole pill is the button; the tail swaps
/// the status mark for an arrow on hover.
class WorkflowAgentPillOpen {
  const WorkflowAgentPillOpen({required this.onOpen, required this.label});
  final VoidCallback onOpen;
  final String label;
}

/// The subagent pill (WorkflowAgentPill): coloured avatar + name + status
/// mark in the 14px tail. `md` is 32px on the card, `row` 24px in side
/// lists. INFERRED hover (wf-pill-open CSS is not in the export): background
/// lifts one step, the avatar gains an inset ring in the agent's hue, and
/// the arrow replaces the status mark in the tail.
class WorkflowAgentPill extends StatefulWidget {
  const WorkflowAgentPill({
    super.key,
    required this.name,
    required this.laneClass,
    required this.status,
    this.avatarIndex,
    this.enterDelayMs,
    this.open,
    this.inertTitle,
    this.title,
    this.size = WorkflowAgentPillSize.md,
    this.trailing,
  });

  final String name;
  final LaneClass laneClass;
  final StepRunStatus? status;
  final int? avatarIndex;

  /// Entrance delay (a column of pills lands one by one, 30ms apart).
  final int? enterDelayMs;
  final WorkflowAgentPillOpen? open;

  /// Why a closed pill does nothing ("a subagent has a transcript once it
  /// starts"); falls back to title / name.
  final String? inertTitle;
  final String? title;
  final WorkflowAgentPillSize size;
  final Widget? trailing;

  @override
  State<WorkflowAgentPill> createState() => _WorkflowAgentPillState();
}

enum WorkflowAgentPillSize { md, row }

class _WorkflowAgentPillState extends State<WorkflowAgentPill> {
  bool _hover = false;

  @override
  Widget build(BuildContext context) {
    final tinted = widget.laneClass == LaneClass.agent;
    final settled =
        widget.status != null && widget.status != StepRunStatus.pending;
    final hasTail = settled || widget.open != null;
    final row = widget.size == WorkflowAgentPillSize.row;
    final c = context.colors;
    final type = context.typography;
    final avatarColor =
        tinted ? agentFaceColor(widget.avatarIndex, widget.name) : null;

    final body = Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        Container(
          decoration: tinted && _hover && widget.open != null
              ? BoxDecoration(
                  borderRadius: BorderRadius.circular(7),
                  border: Border.all(color: avatarColor!),
                )
              : null,
          child: LaneGlyph(
            laneClass: widget.laneClass,
            name: widget.name,
            avatarIndex: widget.avatarIndex,
            status: widget.status,
            size: row ? 14 : 16,
            color: tinted ? avatarColor : c.foregroundSubtle,
          ),
        ),
        SizedBox(width: row ? 6 : 8),
        Flexible(
          child: Text(
            widget.name,
            overflow: TextOverflow.ellipsis,
            maxLines: 1,
            style: type.sm.copyWith(
              color: settled ? c.foreground : c.foregroundSubtle,
            ),
          ),
        ),
        if (hasTail) ...[
          SizedBox(
            width: 14,
            height: 14,
            child: _hover && widget.open != null
                ? LucideIcon(LucideGlyph.arrowUpRight,
                    size: 14, color: c.foregroundSubtlest)
                : PillStatusMark(status: widget.status),
          ),
        ],
        if (widget.trailing != null) widget.trailing!,
      ],
    );

    Widget pill = Container(
      height: row ? 24 : 32,
      padding: EdgeInsets.only(left: row ? 4 : 8, right: row ? 6 : 10),
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(999),
        color: row
            ? (_hover && widget.open != null ? c.surface : null)
            : (_hover && widget.open != null ? c.surfaceHover : c.surface),
      ),
      child: body,
    );

    final delay = widget.enterDelayMs ?? 0;
    if (delay > 0) {
      // wf-arrive with backwards fill: the pill holds the first frame while
      // it waits. INFERRED keyframes (fade + 4px rise, 160ms).
      pill = TweenAnimationBuilder<double>(
        tween: Tween(begin: 0, end: 1),
        duration: Duration(milliseconds: 160 + delay),
        curve: Interval(delay / (160 + delay), 1, curve: Curves.easeOut),
        builder: (context, v, child) => Opacity(
          opacity: v,
          child:
              Transform.translate(offset: Offset(0, 4 * (1 - v)), child: child),
        ),
        child: pill,
      );
    }

    final tooltip = widget.open == null
        ? (widget.inertTitle ?? widget.title ?? widget.name)
        : (widget.title ?? widget.name);
    pill = Tooltip(message: tooltip, child: pill);

    if (widget.open == null) return pill;
    return MouseRegion(
      onEnter: (_) => setState(() => _hover = true),
      onExit: (_) => setState(() => _hover = false),
      child: GestureDetector(
        onTap: widget.open!.onOpen,
        child: Semantics(button: true, label: widget.open!.label, child: pill),
      ),
    );
  }
}
