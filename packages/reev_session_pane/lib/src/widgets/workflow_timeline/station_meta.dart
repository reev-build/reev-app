import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../../logic/timeline_holes.dart';
import '../../logic/timeline_model.dart';
import '../../l10n/strings.dart';
import 'lucide_icons.dart';

/// Station-head metadata (StationMeta): the `⟳ n` rounds (only on a loop)
/// and the `a/b` step fraction (only once nodes are observed).
class StationMeta extends StatelessWidget {
  const StationMeta({super.key, required this.station});

  final TimelineStation station;

  @override
  Widget build(BuildContext context) {
    final showRounds = station.onLoop && station.rounds > 0;
    final fraction = station.fraction;
    if (!showRounds && fraction == null) return const SizedBox.shrink();
    final s = PaneStrings.of(context);
    final c = context.colors;
    final type = context.typography;
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        if (showRounds) ...[
          Tooltip(
            message: s.wfTimelineRounds(station.rounds),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                LucideIcon(LucideGlyph.repeat2,
                    size: 10, color: c.foregroundSubtlest),
                const SizedBox(width: 4),
                Text(
                  '${station.rounds}',
                  style: type.monoBase.copyWith(
                    fontSize: type.xs.fontSize,
                    color: c.foregroundSubtlest,
                  ),
                ),
              ],
            ),
          ),
        ],
        if (showRounds && fraction != null)
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 6),
            child: Text('·',
                style: type.xs.copyWith(color: c.foregroundSubtlest)),
          ),
        if (fraction != null)
          Text(
            '${fraction.settled}/${fraction.observed}',
            style: type.monoBase.copyWith(
              fontSize: type.sm.fontSize,
              color: c.foregroundSubtlest,
            ),
          ),
      ],
    );
  }
}

/// The pen mark next to a station filled without phases (HoleFillMark): it
/// IS the fill's head — hovering it frames the station's column on the
/// timeline and in the side pane (`data-fill-head` in the original).
class HoleFillMark extends StatelessWidget {
  const HoleFillMark({super.key, required this.holeId});

  final String holeId;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Container(
      height: 16,
      padding: const EdgeInsets.symmetric(horizontal: 4),
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(4),
        color: c.tag,
      ),
      child: Center(
        child: LucideIcon(LucideGlyph.pen,
            size: 10, color: c.foregroundSubtle),
      ),
    );
  }
}

/// "waiting" next to a station head (HoleWaitingMeta): warning colour, only
/// while the run is parked on this hole.
class HoleWaitingMeta extends StatelessWidget {
  const HoleWaitingMeta({super.key, required this.hole});

  final TimelineHole? hole;

  @override
  Widget build(BuildContext context) {
    if (hole?.state != TimelineHoleState.waiting) {
      return const SizedBox.shrink();
    }
    return Text(
      PaneStrings.of(context).tf('chatToolCallWorkflowHoleWaiting'),
      maxLines: 1,
      softWrap: false,
      style: context.typography.xs.copyWith(color: context.colors.warning),
    );
  }
}

/// The "{n} holes to fill" chip (HolesWaitingChip): pen icon, warning 12%
/// background, same face as the questions chip; tappable when [onOpen] is
/// given (hover lifts to 20%).
class HolesWaitingChip extends StatefulWidget {
  const HolesWaitingChip({super.key, required this.count, this.onOpen});

  final int count;
  final VoidCallback? onOpen;

  @override
  State<HolesWaitingChip> createState() => _HolesWaitingChipState();
}

class _HolesWaitingChipState extends State<HolesWaitingChip> {
  bool _hover = false;

  @override
  Widget build(BuildContext context) {
    if (widget.count <= 0) return const SizedBox.shrink();
    final s = PaneStrings.of(context);
    final c = context.colors;
    final label = s.wfDigestHoles(widget.count);
    Widget chip = Container(
      padding: const EdgeInsets.only(left: 6, right: 8, top: 2, bottom: 2),
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(999),
        color: c.warning.withValues(
            alpha: _hover && widget.onOpen != null ? .20 : .12),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          LucideIcon(LucideGlyph.pen, size: 12, color: c.warning),
          const SizedBox(width: 4),
          Text(
            label,
            style: context.typography.xs.copyWith(
              color: c.warning,
              fontWeight: FontWeight.w500,
            ),
          ),
        ],
      ),
    );
    if (widget.onOpen == null) return chip;
    return MouseRegion(
      onEnter: (_) => setState(() => _hover = true),
      onExit: (_) => setState(() => _hover = false),
      child: GestureDetector(
        onTap: widget.onOpen,
        child: Semantics(button: true, label: label, child: chip),
      ),
    );
  }
}
