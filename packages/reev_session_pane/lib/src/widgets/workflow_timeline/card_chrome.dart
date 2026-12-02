/// WorkflowCardChrome.tsx: the workflow card's header and footer chrome.
///
/// The header is one flex-wrap row: icon + kind word + name on the left,
/// lamp + status word + mono detail + [⤢] + chevron on the right. It does
/// NOT go through ToolLayout: ToolLayout's summary row is inline-flex
/// self-start, the right-aligned status cluster cannot live in it. When the
/// row runs out of room the NAME keeps an 80px floor and the whole right
/// cluster wraps to its own line (ml-auto right-aligns it there); inside the
/// cluster only the detail string gives way (it truncates), chips, status
/// and buttons stay shrink-0 so Configure / Stop / ⤢ never leave the card.
library;

import 'package:flutter/rendering.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../../logic/status_dots.dart';
import '../../logic/workflow_graph.dart';
import '../../l10n/strings.dart';
import '../min_hit_target.dart';
import 'lucide_icons.dart';
import 'status_lamp.dart';

/// WORKFLOW_CARD_ICON: the Workflow lucide glyph, size-4, subtle.
Widget workflowCardIcon(BuildContext context) =>
    LucideIcon(LucideGlyph.workflow, size: 16, color: context.colors.foregroundSubtle);

/// WORKFLOW_RUN_KIND_ID: the run-linked kind words. The same run must be
/// named the same on the card, the round-tail summary, notifications and
/// the details page.
const workflowRunKindMessageIds = <RunStatus, String>{
  RunStatus.pending: 'chat.toolCall.workflow.card.started',
  RunStatus.running: 'chat.toolCall.workflow.card.running',
  RunStatus.completed: 'chat.toolCall.workflow.card.completed',
  RunStatus.errored: 'chat.toolCall.workflow.card.errored',
  RunStatus.stopped: 'chat.toolCall.workflow.card.stopped',
};

/// WORKFLOW_RUN_ENDED_KIND_ID: the neutral kind word when the run fell out
/// of the live projection (eight-run cap eviction / cold restore without a
/// journal hit). The card only says "a run used to be here"; it does not
/// impersonate a terminal state.
const workflowRunEndedKindId = 'chat.toolCall.workflow.card.ended';

/// WORKFLOW_RUN_SUPERSEDED_KIND_ID: the kind word of an amend-superseded run.
const workflowRunSupersededKindId = 'chat.toolCall.workflow.card.superseded';

/// workflowRunKindMessageId: the only entry point for the kind word.
/// stopped ∧ superseded says "superseded", everything else looks the status
/// up. All three consumers (card, round-tail summary, old host run card) go
/// through here, or the same superseded run reads "stopped" in one place
/// and "superseded" in another.
String workflowRunKindMessageId(WorkflowRun run) => isWorkflowRunSuperseded(run)
    ? workflowRunSupersededKindId
    : workflowRunKindMessageIds[run.status]!;

/// wf-swap: swap a word by value — the old word fades out as the new one
/// fades in (key remount per word, so the swap replays on every change).
/// INFERRED: the ref export has no CSS; a 180ms cross-fade matches the
/// "hover and motion" note's enter/exit pairing. Off under reduced motion.
class WfSwap extends StatelessWidget {
  const WfSwap({super.key, required this.swapKey, required this.child});

  final Object swapKey;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final duration = MediaQuery.disableAnimationsOf(context)
        ? Duration.zero
        : const Duration(milliseconds: 180);
    return AnimatedSwitcher(
      duration: duration,
      child: KeyedSubtree(key: ValueKey(swapKey), child: child),
    );
  }
}

/// animated-gradient-text: the running kind word's light sweep (the same
/// expression as ToolLayout's isRunning). INFERRED: no CSS in the ref
/// export; a 1.6s linear highlight band sweeping across the foreground
/// text, off under reduced motion.
class LiveGradientText extends StatefulWidget {
  const LiveGradientText({super.key, required this.text, required this.style});

  final String text;
  final TextStyle style;

  @override
  State<LiveGradientText> createState() => _LiveGradientTextState();
}

class _LiveGradientTextState extends State<LiveGradientText>
    with SingleTickerProviderStateMixin {
  late final AnimationController _c = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 1600),
  )..repeat();

  @override
  void dispose() {
    _c.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final base = widget.style.color ?? context.colors.foreground;
    final brightness = Theme.of(context).brightness;
    final shine = Color.lerp(
        base, brightness == Brightness.dark ? Colors.white : Colors.black, .55)!;
    if (MediaQuery.disableAnimationsOf(context)) {
      return Text(widget.text, style: widget.style);
    }
    return AnimatedBuilder(
      animation: _c,
      builder: (context, child) {
        // Sweep a narrow highlight band across the text: band center moves
        // from -0.2 to 1.2 of the text width.
        final t = -0.2 + _c.value * 1.4;
        return ShaderMask(
          blendMode: BlendMode.srcIn,
          shaderCallback: (rect) => LinearGradient(
            colors: [base, shine, base],
            stops: [
              (t - .18).clamp(0.0, 1.0),
              t.clamp(0.0, 1.0),
              (t + .18).clamp(0.0, 1.0),
            ],
          ).createShader(rect),
          child: child,
        );
      },
      child: Text(widget.text, style: widget.style),
    );
  }
}

/// A ghost icon button (Button variant=ghost size=icon-md): no chrome of
/// its own, 28px visual box, hit target grown to the 48dp touch floor
/// without moving the layout (MinHitTarget). INFERRED: button.tsx is not in
/// the ref drop; icon-md is ported as a 28px box.
class GhostIconButton extends StatelessWidget {
  const GhostIconButton({
    super.key,
    required this.tooltip,
    required this.onTap,
    required this.child,
    this.expanded,
    this.boxSize = 28,
  });

  final String tooltip;

  /// Null renders the button disabled (the ghost stays, the tap dies).
  final VoidCallback? onTap;
  final Widget child;

  /// aria-expanded, when the button toggles something.
  final bool? expanded;

  /// The visual box edge: 28 (icon-md, card chrome), 20 (icon-xs, the
  /// settings lines' reset chip).
  final double boxSize;

  @override
  Widget build(BuildContext context) {
    return MinHitTarget(
      minSize: ReevSpacing.minTouchTarget,
      child: Tooltip(
        message: tooltip,
        child: Semantics(
          button: true,
          label: tooltip,
          expanded: expanded,
          child: InkResponse(
            onTap: onTap,
            radius: 20,
            child: SizedBox(
                width: boxSize, height: boxSize, child: Center(child: child)),
          ),
        ),
      ),
    );
  }
}

/// WorkflowRunStatus: the run-level status — lamp + word, always paired
/// (invariant 3). `stopped` appends the reason word; a run whose resumable
/// bit is set appends one more word, because "stopped" says the action but
/// not the consequence — the user should not have to open the details page
/// to learn they lost nothing.
class WorkflowRunStatus extends StatelessWidget {
  const WorkflowRunStatus({super.key, this.status, this.run, this.testId});

  /// When absent, [run].status is used (at least one of the two).
  final RunStatus? status;

  /// The source object carrying stopReason / resumable.
  final WorkflowRun? run;

  /// Test hook, mirrors data-testid.
  final String? testId;

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final t = context.typography;
    final effectiveStatus = status ?? run?.status ?? RunStatus.pending;
    final String? reason = run == null
        ? null
        : readWorkflowRunStopReason(
            WorkflowRun(status: effectiveStatus, stopReason: run!.stopReason));
    final resumable = run?.resumable == true;
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        StatusLamp(spec: runStatusDot(effectiveStatus), size: 8),
        const SizedBox(width: 6),
        WfSwap(
          swapKey: effectiveStatus,
          child: Text(
            s.t(paneMessageKey(
                'chat.toolCall.workflow.run.status.${effectiveStatus.name}')),
            key: testId == null ? null : Key(testId!),
            style: t.sm.copyWith(color: lampRoleColor(context, runStatusTextRole(effectiveStatus))),
          ),
        ),
        if (reason != null) ...[
          const SizedBox(width: 6),
          Text(
            '· ${s.t(paneMessageKey(workflowRunStopReasonMessageId(reason)))}',
            key: testId == null ? null : Key('$testId-reason'),
            style: t.sm.copyWith(color: context.colors.foregroundSubtlest),
          ),
        ],
        if (resumable) ...[
          const SizedBox(width: 6),
          Text(
            '· ${s.t('chatToolCallWorkflowRunResumable')}',
            key: testId == null ? null : Key('$testId-resumable'),
            style: t.sm.copyWith(color: context.colors.foregroundSubtlest),
          ),
        ],
      ],
    );
  }
}

/// WorkflowStaticStatus: the static (not yet run-linked) status — an empty
/// ring lamp plus one word ("compiled").
class WorkflowStaticStatus extends StatelessWidget {
  const WorkflowStaticStatus({super.key, required this.word});

  final String word;

  @override
  Widget build(BuildContext context) {
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        StatusLamp(spec: runStatusDot(RunStatus.pending), size: 8),
        const SizedBox(width: 6),
        Text(
          word,
          key: const Key('workflow-card-static-status'),
          style: context.typography.sm
              .copyWith(color: context.colors.foregroundSubtle),
        ),
      ],
    );
  }
}

/// WorkflowCardHeader: the full header row. See the library doc for the
/// wrap contract.
class WorkflowCardHeader extends StatelessWidget {
  const WorkflowCardHeader({
    super.key,
    required this.kind,
    required this.name,
    required this.expanded,
    this.live = false,
    this.status,
    this.detail,
    this.detailTitle,
    this.leading,
    this.trailing,
    this.onOpenDetails,
    this.onToggle,
    this.toggleLabel,
  });

  /// The kind word; a change replays the wf-swap.
  final String kind;
  final String name;

  /// The running kind word's light sweep (ToolLayout's isRunning).
  final bool live;
  final Widget? status;
  final String? detail;

  /// The detail string's tooltip; only given when the subagent model is
  /// present (it pins the strength and the spec string together).
  final String? detailTitle;

  /// Slot before the status (the round-tail summary's pending-question chip).
  final Widget? leading;

  /// Slot after the detail, before ⤢ (the round-tail summary's Resume).
  final Widget? trailing;
  final VoidCallback? onOpenDetails;
  final bool expanded;

  /// Absent means not collapsible (forceOpen / canToggle=false).
  final VoidCallback? onToggle;

  /// The chevron's a11y name; defaults to the tool card's expand/collapse.
  final String? toggleLabel;

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final c = context.colors;
    final t = context.typography;
    final openLabel = s.t('chatToolCallWorkflowOpenRunDetails');
    final effToggleLabel = toggleLabel ??
        s.t(expanded ? 'chatToolCallCollapseDetails' : 'chatToolCallExpandDetails');

    final kindStyle = t.base.copyWith(fontWeight: FontWeight.w500, color: c.foreground);
    final icon = workflowCardIcon(context);
    final kind = WfSwap(
      key: const Key('workflow-card-kind'),
      swapKey: this.kind,
      child: live
          ? LiveGradientText(text: this.kind, style: kindStyle)
          : Text(this.kind, style: kindStyle, maxLines: 1, softWrap: false),
    );
    // The name is UI text; every status-sharing card header gets the same
    // correction. It keeps an 80px floor: below it the whole status cluster
    // wraps instead of crushing the name to zero width.
    final name = Tooltip(
      message: this.name,
      child: Text(
        this.name,
        key: const Key('workflow-card-name'),
        style: t.base.copyWith(color: c.foregroundSubtle),
        maxLines: 1,
        overflow: TextOverflow.ellipsis,
      ),
    );
    // _ClusterRow applies the 8px gap itself; no interleaved spacers.
    final clusterKids = <Widget>[
        if (leading != null) leading!,
        if (status != null) status!,
        if (detail != null && detail!.isNotEmpty) ...[
          _ClusterDetail(
            child: Builder(builder: (context) {
              final text = Text(
                detail!,
                key: const Key('workflow-card-detail'),
                style: t.base.copyWith(
                  color: c.foregroundSubtlest,
                  fontFeatures: const [FontFeature.tabularFigures()],
                ),
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
              );
              // Only the subagent-model detail carries a tooltip.
              return detailTitle == null
                  ? text
                  : Tooltip(message: detailTitle!, child: text);
            }),
          ),
        ],
        if (trailing != null) trailing!,
        if (onOpenDetails != null)
          GhostIconButton(
            key: const Key('workflow-card-open-details'),
            tooltip: openLabel,
            onTap: onOpenDetails!,
            child: LucideIcon(LucideGlyph.maximize2, size: 14),
          ),
        if (onToggle != null)
          GhostIconButton(
            key: const Key('workflow-card-toggle'),
            tooltip: effToggleLabel,
            expanded: expanded,
            onTap: onToggle!,
            // transition-transform on the chevron; 150ms (Tailwind's
            // transition default). INFERRED: no CSS in the ref export.
            child: AnimatedRotation(
              turns: expanded ? .25 : 0,
              duration: MediaQuery.disableAnimationsOf(context)
                  ? Duration.zero
                  : const Duration(milliseconds: 150),
              child: const LucideIcon(LucideGlyph.chevronRight, size: 16),
            ),
          ),
    ];
    // min-w-0 cluster: hugs its content, only the detail gives way.
    final cluster = _ClusterRow(gap: 8, children: clusterKids);

    return _FlexWrapRow(
      key: const Key('workflow-card-header'),
      nameMinWidth: 80,
      gap: 8,
      runGap: 8,
      children: [icon, kind, name, cluster],
    );
  }
}

/// WorkflowCardFooter: the footer summary row — lamp + status word + list
/// icon + parts joined by `·` + trailing control (the failed state's
/// Resume).
class WorkflowCardFooter extends StatelessWidget {
  const WorkflowCardFooter({
    super.key,
    required this.status,
    this.parts = const [],
    this.trailing,
  });

  final RunStatus status;

  /// The summary parts; absent or empty draws only lamp, status word and
  /// trailing.
  final List<String> parts;
  final Widget? trailing;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    final partStyle = t.sm.copyWith(
      color: c.foregroundSubtle,
      fontFeatures: const [FontFeature.tabularFigures()],
    );
    return Wrap(
      key: const Key('workflow-card-footer'),
      spacing: 8,
      runSpacing: 4,
      crossAxisAlignment: WrapCrossAlignment.center,
      children: [
        WorkflowRunStatus(status: status),
        if (parts.isNotEmpty) ...[
          LucideIcon(LucideGlyph.list, size: 14, color: c.foregroundSubtlest),
          for (var i = 0; i < parts.length; i++)
            // The separator stays glued to its part so the wrap never
            // breaks between them (the original puts both in one span).
            Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                if (i > 0) ...[
                  Text('·',
                      style: t.sm.copyWith(color: c.foregroundSubtlest)),
                  const SizedBox(width: 8),
                ],
                Text(parts[i], style: partStyle),
              ],
            ),
        ],
        if (trailing != null) trailing!,
      ],
    );
  }
}

/// The header's flex-wrap row. Children in order: icon, kind, name,
/// cluster. When icon + kind + name(80px floor) + cluster + gaps fit, one
/// run: name absorbs the slack and the cluster lands flush right. When they
/// do not, the cluster wraps to its own line and right-aligns there
/// (ml-auto), and the name grows to fill the first line.
class _FlexWrapRow extends MultiChildRenderObjectWidget {
  const _FlexWrapRow({
    super.key,
    required super.children,
    required this.nameMinWidth,
    required this.gap,
    required this.runGap,
  });

  final double nameMinWidth;
  final double gap;
  final double runGap;

  @override
  RenderObject createRenderObject(BuildContext context) =>
      _RenderFlexWrapRow(nameMinWidth: nameMinWidth, gap: gap, runGap: runGap);

  @override
  void updateRenderObject(BuildContext context, _RenderFlexWrapRow ro) {
    ro
      ..nameMinWidth = nameMinWidth
      ..gap = gap
      ..runGap = runGap;
  }
}

class _FlexWrapRowData extends ContainerBoxParentData<RenderBox> {}

class _RenderFlexWrapRow extends RenderBox
    with
        ContainerRenderObjectMixin<RenderBox, _FlexWrapRowData>,
        RenderBoxContainerDefaultsMixin<RenderBox, _FlexWrapRowData> {
  _RenderFlexWrapRow({
    required double nameMinWidth,
    required double gap,
    required double runGap,
  })  : _nameMinWidth = nameMinWidth,
        _gap = gap,
        _runGap = runGap;

  double _nameMinWidth;
  set nameMinWidth(double v) {
    if (v == _nameMinWidth) return;
    _nameMinWidth = v;
    markNeedsLayout();
  }

  double _gap;
  set gap(double v) {
    if (v == _gap) return;
    _gap = v;
    markNeedsLayout();
  }

  double _runGap;
  set runGap(double v) {
    if (v == _runGap) return;
    _runGap = v;
    markNeedsLayout();
  }

  @override
  void setupParentData(RenderBox child) {
    if (child.parentData is! _FlexWrapRowData) {
      child.parentData = _FlexWrapRowData();
    }
  }

  List<RenderBox> get _ordered {
    final out = <RenderBox>[];
    var child = firstChild;
    while (child != null) {
      out.add(child);
      child = (child.parentData! as _FlexWrapRowData).nextSibling;
    }
    return out;
  }

  @override
  void performLayout() {
    final kids = _ordered;
    assert(kids.length == 4, 'icon, kind, name, cluster');
    final icon = kids[0];
    final kind = kids[1];
    final name = kids[2];
    final cluster = kids[3];
    final maxW =
        constraints.hasBoundedWidth ? constraints.maxWidth : double.infinity;

    icon.layout(const BoxConstraints(), parentUsesSize: true);
    kind.layout(BoxConstraints(maxWidth: maxW), parentUsesSize: true);
    cluster.layout(BoxConstraints(maxWidth: maxW), parentUsesSize: true);
    // The name's HYPOTHETICAL main size (its natural width, floored at
    // 80px) decides the wrap, as in CSS flex-wrap; only after the lines
    // are split does the name flex inside its line.
    name.layout(BoxConstraints(maxWidth: maxW), parentUsesSize: true);
    final nameHyp =
        name.size.width < _nameMinWidth ? _nameMinWidth : name.size.width;

    final singleW = icon.size.width +
        kind.size.width +
        cluster.size.width +
        3 * _gap +
        nameHyp;
    final bool wrapped = singleW > maxW;
    // Single run: the name absorbs the slack and the cluster lands flush
    // right. Wrapped: the name fills the first line (80px floor; below
    // that it overflows, exactly like the CSS min-width).
    final firstLineNameW = wrapped
        ? (maxW - icon.size.width - kind.size.width - 2 * _gap)
            .clamp(_nameMinWidth, double.infinity)
            .toDouble()
        : maxW -
            icon.size.width -
            kind.size.width -
            cluster.size.width -
            3 * _gap;
    name.layout(
        BoxConstraints.tightFor(width: maxW.isFinite ? firstLineNameW : null),
        parentUsesSize: true);

    double y = 0;
    final h1 = [icon.size.height, kind.size.height, name.size.height]
        .reduce((a, b) => a > b ? a : b);
    double x = 0;
    (icon.parentData! as _FlexWrapRowData).offset =
        Offset(x, (h1 - icon.size.height) / 2);
    x += icon.size.width + _gap;
    (kind.parentData! as _FlexWrapRowData).offset =
        Offset(x, (h1 - kind.size.height) / 2);
    x += kind.size.width + _gap;
    (name.parentData! as _FlexWrapRowData).offset =
        Offset(x, (h1 - name.size.height) / 2);
    if (wrapped) {
      y = h1 + _runGap;
      final cx = maxW.isFinite ? maxW - cluster.size.width : 0.0;
      (cluster.parentData! as _FlexWrapRowData).offset = Offset(cx, y);
      y += cluster.size.height;
    } else {
      (cluster.parentData! as _FlexWrapRowData).offset =
          Offset(x + name.size.width + _gap, (h1 - cluster.size.height) / 2);
      y = h1;
    }
    final width = maxW.isFinite
        ? maxW
        : x + name.size.width + _gap + cluster.size.width;
    size = constraints.constrain(Size(width, y));
  }

  @override
  void paint(PaintingContext context, Offset offset) =>
      defaultPaint(context, offset);

  @override
  bool hitTestChildren(BoxHitTestResult result, {required Offset position}) =>
      defaultHitTestChildren(result, position: position);
}


/// Marks the cluster's detail child: the one slot that shrinks (CSS
/// min-w-0 + truncate) when the cluster runs out of room.
class _ClusterDetail extends ParentDataWidget<_ClusterData> {
  const _ClusterDetail({required super.child});

  @override
  void applyParentData(RenderObject renderObject) {
    final data = renderObject.parentData! as _ClusterData;
    if (!data.isDetail) {
      data.isDetail = true;
      renderObject.parent!.markNeedsLayout();
    }
  }

  @override
  Type get debugTypicalAncestorWidgetClass => _ClusterRow;
}

class _ClusterData extends ContainerBoxParentData<RenderBox> {
  bool isDetail = false;
}

/// The right status cluster: items-center gap-2, hugs its content
/// (shrink-0 slots), and only the detail slot shrinks below its natural
/// width (min-w-0 + truncate). A Row cannot express this: a flex child
/// makes the row take the full constraint, which would wrap the header
/// early and spread the buttons.
class _ClusterRow extends MultiChildRenderObjectWidget {
  const _ClusterRow({required this.gap, required super.children});

  final double gap;

  @override
  RenderObject createRenderObject(BuildContext context) =>
      _RenderClusterRow(gap: gap);

  @override
  void updateRenderObject(BuildContext context, _RenderClusterRow ro) {
    ro.gap = gap;
  }
}

class _RenderClusterRow extends RenderBox
    with
        ContainerRenderObjectMixin<RenderBox, _ClusterData>,
        RenderBoxContainerDefaultsMixin<RenderBox, _ClusterData> {
  _RenderClusterRow({required double gap}) : _gap = gap;

  double _gap;
  set gap(double v) {
    if (v == _gap) return;
    _gap = v;
    markNeedsLayout();
  }

  @override
  void setupParentData(RenderBox child) {
    if (child.parentData is! _ClusterData) child.parentData = _ClusterData();
  }

  List<RenderBox> get _ordered {
    final out = <RenderBox>[];
    var child = firstChild;
    while (child != null) {
      out.add(child);
      child = (child.parentData! as _ClusterData).nextSibling;
    }
    return out;
  }

  @override
  void performLayout() {
    final kids = _ordered;
    final maxW =
        constraints.hasBoundedWidth ? constraints.maxWidth : double.infinity;
    RenderBox? detail;
    var fixedW = 0.0;
    var height = 0.0;
    for (final kid in kids) {
      if ((kid.parentData! as _ClusterData).isDetail) {
        detail = kid;
        continue;
      }
      kid.layout(BoxConstraints(maxWidth: maxW), parentUsesSize: true);
      fixedW += kid.size.width;
      if (kid.size.height > height) height = kid.size.height;
    }
    final gapCount = kids.isEmpty ? 0 : kids.length - 1;
    final gaps = _gap * gapCount;
    if (detail != null) {
      final remaining = maxW - fixedW - gaps;
      detail.layout(
          BoxConstraints(maxWidth: remaining < 0 ? 0 : remaining),
          parentUsesSize: true);
      fixedW += detail.size.width;
      if (detail.size.height > height) height = detail.size.height;
    }
    var x = 0.0;
    for (final kid in kids) {
      (kid.parentData! as _ClusterData).offset =
          Offset(x, (height - kid.size.height) / 2);
      x += kid.size.width + _gap;
    }
    final width = kids.isEmpty ? 0.0 : x - _gap;
    size = constraints.constrain(Size(width, height));
  }

  @override
  void paint(PaintingContext context, Offset offset) =>
      defaultPaint(context, offset);

  @override
  bool hitTestChildren(BoxHitTestResult result, {required Offset position}) =>
      defaultHitTestChildren(result, position: position);
}
