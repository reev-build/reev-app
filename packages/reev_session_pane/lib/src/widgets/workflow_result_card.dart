/// The CreateWorkflow / AmendWorkflow / FillWorkflowHole result card: the
/// pane renderer for the `create_workflow` display payload
/// (parseCreateWorkflowDisplay). Port of the original's
/// WorkflowDiagnosticsSection (workflow-diagnostics.tsx) plus a static
/// read of the bounded causality graph: phase groups when the phase
/// vocabulary is present, lane groups otherwise, step locations when the
/// payload carries them, approximate locations marked with `~`.
///
/// The graph layer is deliberately a list, not the live timeline: this card
/// renders a tool RESULT (no run state to animate), and the permission
/// block already owns the timeline view of the same graph.
library;

import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../l10n/strings.dart';
import '../logic/create_workflow_display.dart';
import '../logic/workflow_graph.dart';
import 'workflow_permission.dart' show workflowPermissionFormatMessage;
import 'workflow_timeline/lucide_icons.dart';

/// Analyzer-owned rule codes (9001..9099): everything else is a TypeScript
/// code, labeled `TS{n}`. Port of isWorkflowAnalyzerRuleCode.
bool isWorkflowAnalyzerRuleCode(int code) => code >= 9001 && code <= 9099;

/// The result card. Renders nothing only when [display] is null (the
/// pre-payload world); a parsed display with no graph renders the honest
/// empty state, never a blank card.
class WorkflowResultCard extends StatelessWidget {
  const WorkflowResultCard({super.key, required this.display});

  final CreateWorkflowDisplay? display;

  @override
  Widget build(BuildContext context) {
    final display = this.display;
    if (display == null) return const SizedBox.shrink();
    final s = PaneStrings.of(context);
    final colors = context.colors;
    final name = display.fill?.name ?? s.t('wfFallbackName');
    return Container(
      key: const Key('workflow-result-card'),
      decoration: BoxDecoration(
        color: colors.panel,
        borderRadius: BorderRadius.circular(12),
        border: Border.all(color: colors.border),
      ),
      padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          _CardHeader(name: name, display: display),
          if (display.diagnostics.isNotEmpty) ...[
            const SizedBox(height: 8),
            _DiagnosticsSection(display: display),
          ],
          const SizedBox(height: 8),
          _GraphSection(display: display),
        ],
      ),
    );
  }
}

/// Header row: workflow glyph + card name + the compile verdict (neutral
/// foreground; a failed typecheck is feedback to the model, not a run
/// failure, so nothing here is destructive red).
class _CardHeader extends StatelessWidget {
  const _CardHeader({required this.name, required this.display});

  final String name;
  final CreateWorkflowDisplay display;

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final colors = context.colors;
    final toFix = s.tf('wfResultToFix', {'count': '${display.errorCount}'});
    final status = display.ok
        ? s.t('wfResultCompiled')
        : '$toFix · ${s.t('wfResultNotRun')}';
    return Row(
      children: [
        LucideIcon(LucideGlyph.workflow,
            size: 16, color: colors.foregroundSubtle),
        const SizedBox(width: 8),
        Expanded(
          child: Text(
            name,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: TextStyle(fontSize: 13, color: colors.foreground),
          ),
        ),
        const SizedBox(width: 8),
        Text(
          status,
          style: TextStyle(fontSize: 11, color: colors.foregroundSubtle),
        ),
      ],
    );
  }
}

/// Port of WorkflowDiagnosticsSection: title + count, the lede, one row
/// per diagnostic (location chip, message, code label), the truncation
/// note. Neutral chrome on purpose (see the original's comment).
class _DiagnosticsSection extends StatelessWidget {
  const _DiagnosticsSection({required this.display});

  final CreateWorkflowDisplay display;

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final colors = context.colors;
    final total = display.errorCount;
    return Container(
      key: const Key('workflow-result-diagnostics'),
      decoration: BoxDecoration(
        color: colors.surface,
        borderRadius: BorderRadius.circular(8),
        border: Border.all(color: colors.border),
      ),
      padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Row(
            children: [
              Expanded(
                child: Text(
                  s.t('wfFeedbackTitle'),
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: TextStyle(
                      fontSize: 11,
                      fontWeight: FontWeight.w500,
                      color: colors.foregroundSubtle),
                ),
              ),
              Text(
                s.plural('chatToolCallWorkflowFeedbackCount', total),
                style: TextStyle(fontSize: 11, color: colors.foregroundSubtle),
              ),
            ],
          ),
          const SizedBox(height: 4),
          Text(
            s.t('wfFeedbackLede'),
            style: TextStyle(fontSize: 12, color: colors.foregroundSubtle),
          ),
          const SizedBox(height: 6),
          for (final d in display.diagnostics)
            Padding(
              padding: const EdgeInsets.only(top: 4),
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  _LocationChip(line: d.line, column: d.column),
                  const SizedBox(width: 8),
                  Expanded(
                    child: Text(
                      d.message,
                      style: TextStyle(fontSize: 13, color: colors.foreground),
                    ),
                  ),
                  if (d.code != null) ...[
                    const SizedBox(width: 8),
                    Text(
                      isWorkflowAnalyzerRuleCode(d.code!)
                          ? s.tf('wfFeedbackRule', {'code': '${d.code}'})
                          : 'TS${d.code}',
                      style: TextStyle(
                          fontSize: 11,
                          fontFamily: 'monospace',
                          color: colors.foregroundSubtlest),
                    ),
                  ],
                ],
              ),
            ),
          if (display.truncated) ...[
            const SizedBox(height: 6),
            Text(
              s.t('wfTruncated'),
              style: TextStyle(fontSize: 11, color: colors.foregroundSubtle),
            ),
          ],
        ],
      ),
    );
  }
}

/// Mono `L{line}:C{column}` chip; a leading `~` marks an approximate
/// location (a step expanded from a may-set lane inherits the source
/// site's position).
class _LocationChip extends StatelessWidget {
  const _LocationChip(
      {required this.line, this.column, this.approximate = false});

  final int line;
  final int? column;
  final bool approximate;

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final colors = context.colors;
    final text = column != null ? 'L$line:C$column' : 'L$line';
    final chip = Container(
      padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 2),
      decoration: BoxDecoration(
        color: colors.surface,
        borderRadius: BorderRadius.circular(4),
      ),
      child: Text(
        approximate ? '~$text' : text,
        style: TextStyle(
            fontSize: 11,
            fontFamily: 'monospace',
            color: colors.foregroundSubtle),
      ),
    );
    if (!approximate) return chip;
    return Tooltip(message: s.t('wfLocApprox'), child: chip);
  }
}

/// The causality graph as a static grouped list. Empty union (graph null
/// or no steps) renders the honest empty state the reference names ("no
/// site could be analysed"), never a blank card.
class _GraphSection extends StatelessWidget {
  const _GraphSection({required this.display});

  final CreateWorkflowDisplay display;

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final colors = context.colors;
    final graph = display.graph;
    if (graph == null || graph.steps.isEmpty) {
      return Padding(
        key: const Key('workflow-result-empty-graph'),
        padding: const EdgeInsets.symmetric(vertical: 4),
        child: Text(
          s.t('wfEmptyGraph'),
          style: TextStyle(fontSize: 12, color: colors.foregroundSubtle),
        ),
      );
    }
    String formatMessage(String id, {Map<String, Object>? values}) =>
        workflowPermissionFormatMessage(PaneStrings.of(context), id, values);
    final laneRefs = laneRefsById(graph.lanes);
    final groups =
        <({String title, int? line, int? column, List<WorkflowStep> steps})>[];
    if (hasPhaseVocabulary(graph)) {
      final members = phaseMembers(graph);
      for (final phase in graph.phases!) {
        final steps = members[phase.id] ?? const <WorkflowStep>[];
        if (steps.isEmpty) continue;
        groups.add((
          title: phaseDisplayName(phase, formatMessage),
          line: phase.line,
          column: phase.column,
          steps: steps,
        ));
      }
      // Steps whose phase id is absent from the table still render.
      final grouped = {for (final g in groups) ...g.steps.map((st) => st.id)};
      final rest = [
        for (final st in graph.steps)
          if (!grouped.contains(st.id)) st,
      ];
      if (rest.isNotEmpty) {
        groups.add((
          title: formatMessage('chat.toolCall.workflow.graph.phase.unphased'),
          line: null,
          column: null,
          steps: rest,
        ));
      }
    } else {
      final byLane = <String, List<WorkflowStep>>{};
      for (final st in graph.steps) {
        byLane.putIfAbsent(st.lane, () => []).add(st);
      }
      final orderedLaneIds = [
        for (final l in graph.lanes)
          if (byLane.containsKey(l.id)) l.id,
        for (final id in byLane.keys)
          if (!graph.lanes.any((l) => l.id == id)) id,
      ];
      for (final laneId in orderedLaneIds) {
        final ref = laneRefs[laneId];
        WorkflowLane? lane;
        for (final l in graph.lanes) {
          if (l.id == laneId) {
            lane = l;
            break;
          }
        }
        // INFERRED: the producer leaves the main lane unnamed and the
        // original never labels it (it is the timeline's main rail); the
        // card names it with the same localized "Script" word the workspace
        // lane uses, since the main lane is the script's own flow.
        groups.add((
          title: laneId == mainLaneId
              ? formatMessage('chat.toolCall.workflow.graph.lane.script')
              : (ref != null ? laneDisplayName(ref, formatMessage) : laneId),
          line: lane?.line,
          column: lane?.column,
          steps: byLane[laneId]!,
        ));
      }
    }
    return Column(
      key: const Key('workflow-result-graph'),
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        for (var gi = 0; gi < groups.length; gi++) ...[
          if (gi > 0) const SizedBox(height: 6),
          Builder(builder: (context) {
            final group = groups[gi];
            return Row(
              children: [
                Expanded(
                  child: Text(
                    group.title,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: TextStyle(
                        fontSize: 11,
                        fontWeight: FontWeight.w500,
                        color: colors.foregroundSubtle),
                  ),
                ),
                if (group.line != null)
                  _LocationChip(line: group.line!, column: group.column),
              ],
            );
          }),
          const SizedBox(height: 2),
          for (final step in groups[gi].steps) _StepRow(step: step),
        ],
        if (graph.holes != null && graph.holes!.isNotEmpty) ...[
          const SizedBox(height: 6),
          Wrap(
            key: const Key('workflow-result-holes'),
            spacing: 8,
            runSpacing: 4,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: [
              Text(s.t('wfHolesLabel'),
                  style: TextStyle(
                      fontSize: 11, color: colors.foregroundSubtlest)),
              for (final hole in graph.holes!)
                Container(
                  height: 22,
                  padding: const EdgeInsets.symmetric(horizontal: 8),
                  decoration: BoxDecoration(
                    color: colors.surface,
                    borderRadius: BorderRadius.circular(6),
                    border: Border.all(color: colors.border),
                  ),
                  child: Row(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      LucideIcon(LucideGlyph.pen,
                          size: 12, color: colors.foregroundSubtle),
                      const SizedBox(width: 4),
                      Text(hole.name ?? hole.siteId,
                          style: TextStyle(
                              fontSize: 11, color: colors.foreground)),
                    ],
                  ),
                ),
            ],
          ),
        ],
        if (graph.truncated) ...[
          const SizedBox(height: 6),
          Text(
            s.t('wfGraphTruncated'),
            style: TextStyle(fontSize: 11, color: colors.foregroundSubtle),
          ),
        ],
      ],
    );
  }
}

/// One step row: kind glyph + label (labelPattern's static shape wins when
/// the producer carried one) + trailing location chip.
class _StepRow extends StatelessWidget {
  const _StepRow({required this.step});

  final WorkflowStep step;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final glyph = switch (step.kind) {
      'world-read' => LucideGlyph.fileText,
      'hole' => LucideGlyph.pen,
      _ => LucideGlyph.messageCircleQuestion,
    };
    final label = formatNamePattern(step.labelPattern) ?? step.label ?? step.id;
    return Padding(
      padding: const EdgeInsets.only(top: 4),
      child: Row(
        children: [
          LucideIcon(glyph, size: 14, color: colors.foregroundSubtle),
          const SizedBox(width: 6),
          Expanded(
            child: Text(
              label,
              maxLines: 2,
              overflow: TextOverflow.ellipsis,
              style: TextStyle(fontSize: 13, color: colors.foreground),
            ),
          ),
          if (step.line != null) ...[
            const SizedBox(width: 8),
            _LocationChip(
              line: step.line!,
              column: step.column,
              approximate: step.locationIsApproximate,
            ),
          ],
        ],
      ),
    );
  }
}
