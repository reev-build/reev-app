import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../../logic/roster_model.dart';
import '../../logic/workflow_graph.dart';
import '../../l10n/strings.dart';
import 'lucide_icons.dart';

/// `✓ n · ◌ n · ✕ n · ○ n` (RosterTally): zero counts are absent; each
/// item's tooltip is the full localized sentence.
class RosterTally extends StatelessWidget {
  const RosterTally({super.key, required this.counts});

  final RosterCounts counts;

  static const _order = [
    StepRunStatus.done,
    StepRunStatus.running,
    StepRunStatus.failed,
    StepRunStatus.pending,
  ];

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final c = context.colors;
    final type = context.typography;
    String label(StepRunStatus status, int n) => switch (status) {
          StepRunStatus.done =>
            s.tf('chatToolCallWorkflowTimelineRosterDone', {'count': '$n'}),
          StepRunStatus.running =>
            s.tf('chatToolCallWorkflowTimelineRosterRunning', {'count': '$n'}),
          StepRunStatus.failed =>
            s.tf('chatToolCallWorkflowTimelineRosterFailed', {'count': '$n'}),
          StepRunStatus.pending =>
            s.tf('chatToolCallWorkflowTimelineRosterPending', {'count': '$n'}),
        };
    final items = [
      for (final status in _order)
        if ((counts[status] ?? 0) > 0) (status, counts[status]!),
    ];
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        for (var i = 0; i < items.length; i++) ...[
          if (i > 0) const SizedBox(width: 10),
          Tooltip(
            message: label(items[i].$1, items[i].$2),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                switch (items[i].$1) {
                  StepRunStatus.done => LucideIcon(LucideGlyph.circleCheck,
                      size: 10, color: c.success),
                  StepRunStatus.running =>
                    SpinningLoader(size: 10, color: c.warning),
                  StepRunStatus.failed =>
                    LucideIcon(LucideGlyph.circleX, size: 10, color: c.destructive),
                  StepRunStatus.pending => Container(
                      width: 8,
                      height: 8,
                      decoration: BoxDecoration(
                        shape: BoxShape.circle,
                        border:
                            Border.all(color: c.foregroundSubtlest, width: 1.5),
                      ),
                    ),
                },
                const SizedBox(width: 3),
                Text(
                  '${items[i].$2}',
                  style: type.monoBase.copyWith(
                    fontSize: type.xs.fontSize,
                    fontWeight: FontWeight.w500,
                    color: switch (items[i].$1) {
                      StepRunStatus.done => c.success,
                      StepRunStatus.running => c.warning,
                      StepRunStatus.failed => c.destructive,
                      StepRunStatus.pending => c.foregroundSubtlest,
                    },
                  ),
                ),
              ],
            ),
          ),
        ],
      ],
    );
  }
}

/// The meter (RosterMeter): a 3px bar, segments done · failed · running ·
/// pending left to right, pending on the border colour; `mini` is the 44px
/// version on folded section headers.
class RosterMeter extends StatelessWidget {
  const RosterMeter({super.key, required this.counts, this.mini = false});

  final RosterCounts counts;
  final bool mini;

  static const _order = [
    StepRunStatus.done,
    StepRunStatus.failed,
    StepRunStatus.running,
    StepRunStatus.pending,
  ];

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final segments = [
      for (final status in _order)
        if ((counts[status] ?? 0) > 0)
          (
            counts[status]!,
            switch (status) {
              StepRunStatus.done => c.success,
              StepRunStatus.failed => c.destructive,
              StepRunStatus.running => c.warning,
              StepRunStatus.pending => c.border,
            },
          ),
    ];
    return Semantics(
      label: _ariaLabel(context),
      child: SizedBox(
        height: 3,
        width: mini ? 44 : null,
        child: ClipRRect(
          borderRadius: BorderRadius.circular(1),
          child: Row(
            children: [
              for (var i = 0; i < segments.length; i++) ...[
                if (i > 0) const SizedBox(width: 1),
                Expanded(
                  flex: segments[i].$1,
                  child: Container(
                    constraints: const BoxConstraints(minWidth: 2),
                    color: segments[i].$2,
                  ),
                ),
              ],
            ],
          ),
        ),
      ),
    );
  }

  String _ariaLabel(BuildContext context) {
    final s = PaneStrings.of(context);
    return [
      for (final status in RosterTally._order)
        if ((counts[status] ?? 0) > 0)
          switch (status) {
            StepRunStatus.done => s.tf(
                'chatToolCallWorkflowTimelineRosterDone',
                {'count': '${counts[status]}'}),
            StepRunStatus.running => s.tf(
                'chatToolCallWorkflowTimelineRosterRunning',
                {'count': '${counts[status]}'}),
            StepRunStatus.failed => s.tf(
                'chatToolCallWorkflowTimelineRosterFailed',
                {'count': '${counts[status]}'}),
            StepRunStatus.pending => s.tf(
                'chatToolCallWorkflowTimelineRosterPending',
                {'count': '${counts[status]}'}),
          },
    ].join(', ');
  }
}
