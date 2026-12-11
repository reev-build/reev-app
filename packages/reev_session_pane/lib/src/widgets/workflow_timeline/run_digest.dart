// ============================================================
// The run digest card
// ============================================================
// The lower run card: expanded by default, no chevron but still collapsible;
// the state is carried by the kind word. Port of zcode
// components/workflow-timeline/WorkflowRunDigest.tsx against the declared
// run-digest seam (WorkflowRunDigestSummary) — the host fills it from the
// live projection; absent = the run fell out of the projection (eight-run
// eviction / cold recovery with no journal hit) and the card degrades to a
// neutral single line: the "workflow ended" kind word, no lamp, no rail, no
// Cancel/Resume, only ⤢ when onOpenRun is given.
//
// Not ported: the Configure button (zcode's WorkflowRunSettingsPopover has no
// REEV counterpart yet — the settings popover is its own seam). Everything
// else keeps the original's placement so Configure can take its slot later
// without moving ⤢.

import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../../l10n/strings.dart';
import '../../logic/timeline_holes.dart';
import '../../logic/timeline_model.dart';
import '../../logic/timeline_summary.dart';
import '../../logic/workflow_artifacts.dart';
import '../../logic/workflow_graph.dart';
import '../group_open_memo.dart';
import 'artifacts.dart';
import 'card_chrome.dart';
import 'lucide_icons.dart';
import 'settings_change_row.dart' show paneFormatMessage;
import 'station_meta.dart';
import 'workflow_timeline.dart';

/// The live projection's joined summary for one run (zcode
/// WorkflowRunCardSummary). The host builds it; the pane never invents it.
class WorkflowRunDigestSummary {
  const WorkflowRunDigestSummary({
    required this.runId,
    required this.run,
    this.toolCallId,
    this.truncated = false,
    this.nodesTotal,
  });

  final String runId;
  final String? toolCallId;
  final WorkflowRun run;

  /// `run.truncated`: the instance table stopped at the maxNodes boundary.
  /// Small tables (reports/artifacts/phases) hitting their own cap also set
  /// it on the wire, so the notice still checks shown < total.
  final bool truncated;

  /// 表内 + 表外 step total (workflowRunStepCounts.total); absent = the run's
  /// listed nodes are the whole count.
  final int? nodesTotal;
}

class WorkflowRunDigest extends StatefulWidget {
  const WorkflowRunDigest({
    super.key,
    required this.name,
    required this.runId,
    this.graph,
    this.holeLabels,
    this.summary,
    this.pendingQuestions = 0,
    this.onOpenRun,
    this.onResume,
    this.onCancel,
    this.onOpenPill,
    this.onOpenWorkspace,
    this.onOpenArtifact,
    this.artifacts = const [],
    this.subagentModelProviderName,
  });

  final String? name;
  final String runId;

  /// The run's launching graph (found by the launching toolCallId); absent =
  /// the stage line cannot be drawn (the row window did not bring the
  /// launching row).
  final WorkflowGraph? graph;

  /// Names/types of the completed fills; the fill head's text comes from it.
  final HoleLabels? holeLabels;

  /// Absent = degraded neutral single line (see the file header).
  final WorkflowRunDigestSummary? summary;

  /// Questions parked on this run; > 0 puts a warning chip in the header.
  final int pendingQuestions;

  /// Open run details; absent = no ⤢, chips not tappable, the "n more" line
  /// static. A [phaseId] lands the details page on that station: only the
  /// "n more" row carries one; ⤢ and the question chip open the whole run.
  final void Function({String? phaseId})? onOpenRun;

  /// Resume the run; rendered only when run.resumable and given. The future completes with the
  /// host's answer: a refusal is shown under the card with the host's own words and a retry.
  final Future<void> Function()? onResume;

  /// Stop the run; rendered only when running and given. Shares the header
  /// slot with Resume — the two states are mutually exclusive.
  ///
  /// Returns the host's own sentence when the cancel was refused, null when it was
  /// accepted: the button un-presses and the card carries the sentence.
  final Future<String?> Function()? onCancel;

  final void Function(TimelinePill)? onOpenPill;
  final void Function(TimelinePill)? onOpenWorkspace;

  /// Open an artifact tab; absent = artifact pills disabled.
  final ValueChanged<String>? onOpenArtifact;

  /// The run's deliverables (run.artifacts), from the artifact lookup seam.
  final List<WorkflowCompletionArtifact> artifacts;

  /// providerId -> provider name, from the session model list. Absent falls
  /// back to the bare modelId — never show a providerId.
  final String? Function(String providerId)? subagentModelProviderName;

  @override
  State<WorkflowRunDigest> createState() => _WorkflowRunDigestState();
}

/// 'chat.toolCall.workflow.card.ended' -> 'chatToolCallWorkflowCardEnded'.
String _paneKey(String dotted) {
  final segments = dotted.split('.');
  return segments.first +
      segments
          .skip(1)
          .map((s) => s.isEmpty ? s : s[0].toUpperCase() + s.substring(1))
          .join();
}

class _WorkflowRunDigestState extends State<WorkflowRunDigest> {
  bool _expanded = true;

  /// The host's sentence after a refused stop, cleared on the next attempt.
  String? _cancelRefusal;
  GroupOpenStore? _memo;
  String get _memoKey => 'digest:${widget.runId}';

  @override
  void initState() {
    super.initState();
    // A row remounted after scrolling out of the lazy list comes back as the
    // reader left it (same memo the turn groups use).
    _memo = GroupOpenMemo.maybeOf(context);
    final saved = _memo?.get(_memoKey);
    if (saved != null) _expanded = saved.open;
  }

  /// The host's own sentence from the last refused resume, or null.
  String? _resumeError;
  bool _resuming = false;

  /// The host answers a refusal with its own words (workflow_call maps ServiceError::Project(m)
  /// to code == message == m), so there is nothing to compose here - only something to stop
  /// discarding.
  static String _hostSentence(Object e) {
    try {
      final m = (e as dynamic).message;
      if (m is String && m.isNotEmpty) return m;
    } catch (_) {}
    return '$e';
  }

  Future<void> _resume() async {
    final resume = widget.onResume;
    if (resume == null || _resuming) return;
    setState(() {
      _resuming = true;
      _resumeError = null;
    });
    try {
      await resume();
    } catch (e) {
      if (!mounted) return;
      setState(() => _resumeError = _hostSentence(e));
    } finally {
      if (mounted) setState(() => _resuming = false);
    }
  }

  void _toggle() {
    setState(() => _expanded = !_expanded);
    _memo?.set(_memoKey, open: _expanded, userTouched: true);
  }

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final c = context.colors;
    final t = context.typography;
    final summary = widget.summary;
    final run = summary?.run;

    // The stage line needs both a live projection and a graph: a graph
    // without a projection is all pending lamps and draws a finished run as
    // never run.
    final model =
        widget.graph != null && widget.graph!.steps.isNotEmpty && run != null
            ? buildWorkflowTimeline(widget.graph!, run, widget.holeLabels)
            : null;
    final hasRail = model != null && model.stations.isNotEmpty;
    // Collapsing hides only the agents; the stage line stays as the progress
    // overview. (No copyWith on the model classes: rebuild the two lists.)
    final shown = _expanded || model == null
        ? model
        : WorkflowTimelineModel(
            stations: [
              for (final station in model.stations)
                TimelineStation(
                  id: station.id,
                  naming: station.naming,
                  pills: const [],
                  status: station.status,
                  visited: station.visited,
                  rounds: station.rounds,
                  onLoop: station.onLoop,
                  track: station.track,
                  fraction: station.fraction,
                  unlisted: station.unlisted,
                  typing: station.typing,
                  hole: station.hole,
                  fill: station.fill,
                  ghost: station.ghost,
                ),
            ],
            rails: model.rails,
            arcs: model.arcs,
            bands: model.bands,
            runningIndex: model.runningIndex,
            live: model.live,
            draft: model.draft,
            fills: model.fills,
            holeParents: model.holeParents,
            tailStub: model.tailStub,
          );

    final format = paneFormatMessage(s);
    // Deliberately no lineage on the card: "amended from / superseded by"
    // live on the details page and the confirm dialog only; the card just
    // swaps the kind word — the card is too noisy otherwise.
    final cardDetail = workflowCardDetail(
      format,
      shown ?? model,
      widget.graph,
      run,
      providerName: widget.subagentModelProviderName,
    );
    final live = run?.status == RunStatus.running;
    // The chrome's ids are the dotted zcode ids; the pane's string table
    // keys them camelCase.
    final kind = s.t(_paneKey(summary == null
        ? workflowRunEndedKindId
        : workflowRunKindMessageId(summary.run)));

    // Warning chip: parked questions. Both chips can be present together.
    Widget? questions;
    if (widget.pendingQuestions > 0) {
      final label = s.plural(
          'chatToolCallWorkflowDigestQuestions', widget.pendingQuestions);
      final chip = Container(
        key: const Key('workflow-digest-questions'),
        padding: const EdgeInsetsDirectional.only(
            start: 6, end: 8, top: 2, bottom: 2),
        decoration: BoxDecoration(
          color: Color.alphaBlend(
              c.warning.withValues(alpha: 0.12), c.card.withValues(alpha: 0)),
          borderRadius: BorderRadius.circular(999),
        ),
        child: Row(mainAxisSize: MainAxisSize.min, children: [
          LucideIcon(LucideGlyph.messageCircleQuestion,
              size: 12, color: c.warning),
          const SizedBox(width: 4),
          Text(label,
              style:
                  t.xs.copyWith(color: c.warning, fontWeight: FontWeight.w500)),
        ]),
      );
      questions = widget.onOpenRun == null
          ? chip
          : GestureDetector(
              behavior: HitTestBehavior.opaque,
              onTap: () => widget.onOpenRun!(),
              child: chip,
            );
    }

    // "{n} holes to fill": the pen chip, in the question chip's slot.
    final holesWaiting = (run?.holes ?? const <WorkflowRunHole>[])
        .where((hole) => hole.state == RunHoleState.waiting)
        .length;
    final leading = questions == null && holesWaiting == 0
        ? null
        : Row(mainAxisSize: MainAxisSize.min, children: [
            if (questions != null) questions,
            HolesWaitingChip(
              count: holesWaiting,
              onOpen:
                  widget.onOpenRun == null ? null : () => widget.onOpenRun!(),
            ),
          ]);

    // Stop and Resume are mutually exclusive and share the header's right
    // slot; both take the details page's command.
    Widget? resume;
    if (run?.resumable == true && widget.onResume != null) {
      resume = _DigestTextButton(
        key: const Key('workflow-digest-resume'),
        icon: LucideGlyph.undo2,
        label: s.t('chatToolCallWorkflowRunResume'),
        onTap: _resume,
      );
    }
    Widget? cancel;
    if (live && widget.onCancel != null) {
      cancel = _CancelRunButton(
        key: ValueKey(run!.status),
        onCancel: widget.onCancel!,
        onRefused: (sentence) {
          if (!mounted) return;
          setState(() => _cancelRefusal = sentence);
        },
      );
    }

    // The one resolver: the run's name when it has one, the catalog's own word
    // when it does not. The run id is never drawn - the reference resolves
    // exactly this way (run.name ?? chat.toolCall.workflow.graph.phase.workflow,
    // ref-TaskWorkflowRunLines.tsx:83) and keeps the id in a data attribute.
    final displayName = (widget.name?.trim().isNotEmpty ?? false)
        ? widget.name!.trim()
        : s.t('chatToolCallWorkflowGraphPhaseWorkflow');

    final openDetails =
        widget.onOpenRun == null ? null : () => widget.onOpenRun!();

    Widget card = Container(
      key: Key('workflow-run-digest-${widget.runId}'),
      decoration: BoxDecoration(
        color: c.card.withValues(alpha: 0.7),
        border: Border.all(color: c.border.withValues(alpha: 0.7)),
        borderRadius: BorderRadius.circular(12),
      ),
      padding: const EdgeInsetsDirectional.only(
          start: 14, end: 14, top: 6, bottom: 8),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          WorkflowCardHeader(
            kind: kind,
            name: displayName,
            expanded: _expanded,
            live: live,
            detail: cardDetail?.detail,
            detailTitle: cardDetail?.title,
            leading: leading,
            trailing: resume ?? cancel,
            onOpenDetails: openDetails,
            // No chevron (the original removed the arrow) but still
            // collapsible: the blank card area toggles.
          ),
          // A refused stop says so, here, next to the run it applies to: the
          // control alone cannot tell the user whether the tap landed.
          if (_cancelRefusal != null)
            Padding(
              key: const Key('workflow-digest-cancel-refusal'),
              padding: const EdgeInsetsDirectional.only(top: 6),
              child: Text(_cancelRefusal!,
                  style: t.xs.copyWith(color: c.destructive)),
            ),
          // A refused resume reads the same way, in the host's own words, with
          // the control that asked beside them.
          if (_resumeError != null)
            Padding(
              key: const Key('workflow-digest-resume-error'),
              padding: const EdgeInsetsDirectional.only(top: 6),
              child: Row(
                children: [
                  Expanded(
                    child: Text(
                      _resumeError!,
                      key: const Key('workflow-digest-resume-error-text'),
                      style: t.xs.copyWith(color: c.destructive),
                    ),
                  ),
                  _DigestTextButton(
                    key: const Key('workflow-digest-resume-retry'),
                    icon: LucideGlyph.undo2,
                    label: s.t('chatToolCallWorkflowRunResume'),
                    onTap: _resume,
                  ),
                ],
              ),
            ),
          if (shown != null && hasRail) ...[
            SizedBox(
              key: const Key('workflow-digest-plot'),
              height: timelineHeight(shown) + 8,
              child: WorkflowTimeline(
                model: shown,
                onSelectStation: null, // taps bubble to the card toggle
                onOpenPill: widget.onOpenPill,
                onOpenWorkspace: widget.onOpenWorkspace,
                onOpenMore: widget.onOpenRun == null
                    ? null
                    : (station) => widget.onOpenRun!(phaseId: station.id),
                onOpenFill: widget.onOpenRun == null
                    ? null
                    : (fill) {
                        // The fill head opens the side panel at the fill's
                        // first written station (its title is the head).
                        if (fill.from < 0 ||
                            fill.from >= shown.stations.length) {
                          return;
                        }
                        widget.onOpenRun!(
                            phaseId: shown.stations[fill.from].id);
                      },
              ),
            ),
            // "Details shown for {shown} of {total} steps": the header's
            // counts already say the real totals; this line says only the
            // *details* stopped at the boundary. Present collapsed too — it
            // explains the numbers above, not the pills. Absent without a
            // rail (a single-line card has no counts to qualify).
            if (summary != null && summary.truncated)
              Builder(builder: (context) {
                final shownCount = summary.run.nodes.length;
                final total = summary.nodesTotal ?? shownCount;
                if (shownCount >= total) return const SizedBox.shrink();
                return Padding(
                  key: const Key('workflow-digest-truncated'),
                  padding: const EdgeInsets.only(top: 2),
                  child: Text(
                    s.tf('chatToolCallWorkflowRunTruncated',
                        {'shown': '$shownCount', 'total': '$total'}),
                    style: t.xs.copyWith(color: c.foregroundSubtlest),
                  ),
                );
              }),
          ],
          // The artifact strip: the run's deliverables, present collapsed and
          // expanded alike — the receipt's most useful line.
          if (widget.artifacts.isNotEmpty)
            Padding(
              padding: const EdgeInsets.symmetric(vertical: 2),
              child: WorkflowArtifactStrip(
                key: const Key('workflow-digest-artifacts'),
                artifacts: widget.artifacts,
                // No opener, no control: the link variant draws the icon and the
                // name with no gesture and no hover underline, so the strip stays
                // information instead of a button that does nothing when tapped.
                variant: widget.onOpenArtifact == null
                    ? WorkflowArtifactPillVariant.link
                    : WorkflowArtifactPillVariant.pill,
                onOpenArtifact: widget.onOpenArtifact,
              ),
            ),
        ],
      ),
    );

    if (!hasRail) return card;
    // Only the blank area toggles; child controls keep their own gestures.
    return GestureDetector(
      behavior: HitTestBehavior.opaque,
      onTap: _toggle,
      child: card,
    );
  }
}

/// The header's Stop button: the same ghost-icon shape as ⤢ (no text — the
/// header has no room for a labeled button). "Stopping" is its own local
/// state; the host keys it by run status so a status change remounts and
/// resets it (no post-commit effect setState).
class _CancelRunButton extends StatefulWidget {
  const _CancelRunButton({super.key, required this.onCancel, this.onRefused});

  /// Returns the host's sentence when refused, null when accepted.
  final Future<String?> Function() onCancel;

  /// Called with that sentence, so the card can show it.
  final void Function(String sentence)? onRefused;

  @override
  State<_CancelRunButton> createState() => _CancelRunButtonState();
}

class _CancelRunButtonState extends State<_CancelRunButton> {
  bool _cancelling = false;

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final c = context.colors;
    final label = s.t(_cancelling
        ? 'chatToolCallWorkflowRunCancelling'
        : 'chatToolCallWorkflowRunCancel');
    // Until pressed, the hint says "not discarding" at the moment of the
    // press; once pressed, the decision is made and the hint steps back.
    final tip = _cancelling
        ? label
        : '$label. ${s.t('chatToolCallWorkflowRunStopHint')}';
    return GhostIconButton(
      key: const Key('workflow-digest-cancel'),
      tooltip: tip,
      onTap: _cancelling
          ? null
          : () async {
              setState(() => _cancelling = true);
              final refusal = await widget.onCancel();
              // Accepted: stay "Stopping…" until the next snapshot replaces the row.
              if (refusal == null || !mounted) return;
              // Refused: the control is live again and the card says why.
              setState(() => _cancelling = false);
              widget.onRefused?.call(refusal);
            },
      child:
          LucideIcon(LucideGlyph.square, size: 14, color: c.foregroundSubtle),
    );
  }
}

/// The Resume button: outline button, undo icon + label.
class _DigestTextButton extends StatelessWidget {
  const _DigestTextButton({
    super.key,
    required this.icon,
    required this.label,
    required this.onTap,
  });

  final LucideGlyph icon;
  final String label;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    return GestureDetector(
      behavior: HitTestBehavior.opaque,
      onTap: onTap,
      child: Container(
        padding: const EdgeInsetsDirectional.only(
            start: 10, end: 10, top: 5, bottom: 5),
        decoration: BoxDecoration(
          border: Border.all(color: c.border),
          borderRadius: BorderRadius.circular(8),
        ),
        child: Row(mainAxisSize: MainAxisSize.min, children: [
          LucideIcon(icon, size: 14, color: c.foreground),
          const SizedBox(width: 6),
          Text(label, style: t.sm.copyWith(color: c.foreground)),
        ]),
      ),
    );
  }
}
