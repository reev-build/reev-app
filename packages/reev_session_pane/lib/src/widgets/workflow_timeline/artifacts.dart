/// Port of the workflow artifact surfaces:
/// workflow-timeline/WorkflowArtifactPill.tsx, WorkflowArtifactStrip.tsx,
/// WorkflowArtifactTile.tsx (+ ArtifactSheetGlyph), WorkflowArtifactRow.tsx,
/// WorkflowArtifactIndex.tsx and WorkflowCompletionArtifacts.tsx, with
/// app-shell/workflow-artifacts/artifactPresentation.tsx (ArtifactKindIcon,
/// ArtifactDetail). Verified against zai-org/ZCode v4.0.0 (2026-11-23).
///
/// One artifact looks the same in all four places (the original's reason for
/// extracting the presentation layer). Every surface is gated on the open
/// callback: what was delivered is a fact, whether it can be opened is a
/// capability, so a missing callback renders a quiet disabled state, never a
/// dead button. Previews are caller-supplied; when a caller cannot render
/// one (PDF, binary, bytes not in yet) the honest sheet glyph shows instead.
library;

import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../../logic/workflow_artifacts.dart';
import '../../l10n/strings.dart';
import 'lucide_icons.dart';

/// Entrance stagger (PILL_STAGGER_MS in WorkflowTimeline.tsx); the pane's
/// workflow_timeline.dart keeps the same constant for its own pills.
const int artifactPillStaggerMs = 30;

/// The kind icon (ArtifactKindIcon). The original draws the markdown member
/// with the .md file-type icon; the pane substitutes the lucide document
/// glyph (file-text) so the strip stays asset-free — same "document" read.
class WorkflowArtifactKindIcon extends StatelessWidget {
  const WorkflowArtifactKindIcon({
    super.key,
    required this.kind,
    this.size = 16,
    this.color,
  });

  final WorkflowArtifactKind kind;
  final double size;
  final Color? color;

  @override
  Widget build(BuildContext context) {
    final glyph = switch (kind) {
      WorkflowArtifactKind.file => LucideGlyph.file,
      WorkflowArtifactKind.markdown => LucideGlyph.fileText,
      WorkflowArtifactKind.chart => LucideGlyph.chartLine,
      WorkflowArtifactKind.table => LucideGlyph.table,
      WorkflowArtifactKind.metrics => LucideGlyph.gauge,
      WorkflowArtifactKind.board => LucideGlyph.squareKanban,
    };
    return LucideIcon(glyph,
        size: size, color: color ?? context.colors.foregroundSubtle);
  }
}

enum WorkflowArtifactPillSize { md, sm }

enum WorkflowArtifactPillVariant { pill, link }

/// The wf-arrive entrance (fade + 4px rise, 160ms, backwards fill while the
/// delay runs), shared with the subagent pill.
Widget _arrive(Widget child, int? enterDelayMs) {
  final delay = enterDelayMs ?? 0;
  if (delay <= 0) return child;
  return TweenAnimationBuilder<double>(
    tween: Tween(begin: 0, end: 1),
    duration: Duration(milliseconds: 160 + delay),
    curve: Interval(delay / (160 + delay), 1, curve: Curves.easeOut),
    builder: (context, v, child) => Opacity(
      opacity: v,
      child: Transform.translate(offset: Offset(0, 4 * (1 - v)), child: child),
    ),
    child: child,
  );
}

/// The version tail: `v{n}` from v2 (keyed on the version so a republish
/// pops in once), yielding to the open arrow on hover.
class _ArtifactTail extends StatelessWidget {
  const _ArtifactTail({
    required this.version,
    required this.showVersion,
    required this.hover,
    required this.openable,
    required this.size,
    required this.versionLabel,
    required this.versionTailLabel,
  });

  final int version;
  final bool showVersion;
  final bool hover;
  final bool openable;
  final WorkflowArtifactPillSize size;

  final String versionLabel;
  final String versionTailLabel;

  @override
  Widget build(BuildContext context) {
    if (!showVersion && !openable) return const SizedBox.shrink();
    final c = context.colors;
    final t = context.typography;
    final md = size == WorkflowArtifactPillSize.md;
    final tail = md ? 14.0 : 12.0;
    return SizedBox(
      width: tail,
      height: tail,
      child: Stack(
        alignment: Alignment.center,
        children: [
          if (showVersion && !(hover && openable))
            Tooltip(
              message: versionLabel,
              child: Text(
                versionTailLabel,
                key: ValueKey(version),
                style: t.monoBase.copyWith(
                    fontSize: t.xs.fontSize,
                    height: 1,
                    color: c.foregroundSubtlest,
                    fontFeatures: const [FontFeature.tabularFigures()]),
              ),
            ),
          if (openable && hover)
            LucideIcon(LucideGlyph.arrowUpRight,
                size: tail, color: c.foregroundSubtlest),
        ],
      ),
    );
  }
}

/// WorkflowArtifactPill: kind icon + title (+ detail + version tail). `md`
/// (32px) where pills live; `sm` (24px) inside single lines. The `link`
/// variant reuses the Read-link syntax for notification summaries.
class WorkflowArtifactPill extends StatefulWidget {
  const WorkflowArtifactPill({
    super.key,
    required this.artifact,
    this.onOpen,
    this.size = WorkflowArtifactPillSize.md,
    this.variant = WorkflowArtifactPillVariant.pill,
    this.detail,
    this.fill = false,
    this.truncateTitle = false,
    this.tooltip,
    this.enterDelayMs,
  });

  final WorkflowArtifactData artifact;

  /// Presence IS the gate: absent = a quiet disabled pill.
  final ValueChanged<String>? onOpen;
  final WorkflowArtifactPillSize size;
  final WorkflowArtifactPillVariant variant;

  /// Monospace detail between name and tail (side rows: `PDF · 1.2 MB`).
  final Widget? detail;

  /// Name fills the remaining width (side rows); absent = hug content.
  final bool fill;

  /// Strips truncate the title at 24 chars (full title in the tooltip).
  final bool truncateTitle;

  /// Tooltip override; default `<kind word> · <title>`.
  final String? tooltip;
  final int? enterDelayMs;

  @override
  State<WorkflowArtifactPill> createState() => _WorkflowArtifactPillState();
}

class _WorkflowArtifactPillState extends State<WorkflowArtifactPill> {
  bool _hover = false;

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final c = context.colors;
    final t = context.typography;
    final a = widget.artifact;
    final openable = widget.onOpen != null;
    final fullTitle = artifactDisplayTitle(id: a.id, title: a.title);
    final label =
        widget.truncateTitle ? truncateArtifactChipTitle(fullTitle) : fullTitle;
    final kindLabel = s.t(artifactKindMessageKey(a.kind));
    final version = a.version ?? 1;
    final showVersion = version >= 2;
    final md = widget.size == WorkflowArtifactPillSize.md;
    final versionLabel = s
        .tf('chatToolCallWorkflowRunArtifactsVersion', {'version': '$version'});
    final versionTail = s.tf(
        'chatToolCallWorkflowRunArtifactsVersionTail', {'version': '$version'});
    final tooltip = widget.tooltip ?? '$kindLabel · $fullTitle';

    if (widget.variant == WorkflowArtifactPillVariant.link) {
      Widget link = Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          WorkflowArtifactKindIcon(
              kind: a.kind, size: 16, color: c.foregroundSubtle),
          const SizedBox(width: 6),
          Flexible(
            child: Text(
              label,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: t.base.copyWith(
                color: c.foregroundSubtle,
                decoration:
                    _hover && openable ? TextDecoration.underline : null,
              ),
            ),
          ),
          if (showVersion)
            Text(versionLabel,
                style: t.base.copyWith(color: c.foregroundSubtle)),
        ],
      );
      link = Tooltip(message: tooltip, child: link);
      if (!openable) return link;
      return MouseRegion(
        onEnter: (_) => setState(() => _hover = true),
        onExit: (_) => setState(() => _hover = false),
        child: GestureDetector(
          onTap: () => widget.onOpen!(a.id),
          child: Semantics(
            button: true,
            label: '${s.t('chatToolCallWorkflowRunArtifactsOpen')}: $fullTitle',
            child: link,
          ),
        ),
      );
    }

    final body = Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        WorkflowArtifactKindIcon(
            kind: a.kind, size: 16, color: c.foregroundSubtle),
        SizedBox(width: md ? 8 : 6),
        Flexible(
          child: Text(
            label,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: (md ? t.sm : t.xs).copyWith(color: c.foreground),
          ),
        ),
        if (widget.detail != null) ...[
          SizedBox(width: md ? 8 : 6),
          DefaultTextStyle(
            style: t.monoBase.copyWith(
                fontSize: t.xs.fontSize,
                color: c.foregroundSubtlest,
                fontFeatures: const [FontFeature.tabularFigures()]),
            child: widget.detail!,
          ),
        ],
        if (showVersion || openable) ...[
          SizedBox(width: md ? 8 : 6),
          _ArtifactTail(
            version: version,
            showVersion: showVersion,
            hover: _hover,
            openable: openable,
            size: widget.size,
            versionLabel: versionLabel,
            versionTailLabel: versionTail,
          ),
        ],
      ],
    );

    Widget pill = Container(
      height: md ? 32 : 24,
      padding: EdgeInsetsDirectional.only(start: md ? 8 : 6, end: md ? 10 : 8),
      decoration: BoxDecoration(
        color: _hover && openable ? c.surfaceHover : c.surface,
        borderRadius: BorderRadius.circular(md ? 9 : 6),
      ),
      child: body,
    );
    if (widget.fill) pill = SizedBox(width: double.infinity, child: pill);
    pill = _arrive(pill, widget.enterDelayMs);
    pill = Tooltip(message: tooltip, child: pill);
    if (!openable) return pill;
    return MouseRegion(
      onEnter: (_) => setState(() => _hover = true),
      onExit: (_) => setState(() => _hover = false),
      child: GestureDetector(
        onTap: () => widget.onOpen!(a.id),
        child: Semantics(
          button: true,
          label: '${s.t('chatToolCallWorkflowRunArtifactsOpen')}: $fullTitle',
          child: pill,
        ),
      ),
    );
  }
}

/// WorkflowArtifactStrip: one row of artifact pills, at most
/// [artifactChipMaxVisible] visible, the rest folded into a `+N` (`+…` when
/// the emission side cut the list). Pill taps are the pills' own; gaps and
/// the fold belong to whatever surface hosts the strip.
class WorkflowArtifactStrip extends StatelessWidget {
  const WorkflowArtifactStrip({
    super.key,
    required this.artifacts,
    this.size = WorkflowArtifactPillSize.md,
    this.variant = WorkflowArtifactPillVariant.pill,
    this.onOpenArtifact,
    this.truncated = false,
  });

  final List<WorkflowArtifactData> artifacts;
  final WorkflowArtifactPillSize size;
  final WorkflowArtifactPillVariant variant;
  final ValueChanged<String>? onOpenArtifact;

  /// The list was cut before it got here: the fold cannot know N, write `…`.
  final bool truncated;

  @override
  Widget build(BuildContext context) {
    if (artifacts.isEmpty) return const SizedBox.shrink();
    final s = PaneStrings.of(context);
    final c = context.colors;
    final t = context.typography;
    final md = size == WorkflowArtifactPillSize.md;
    final visible = artifacts.take(artifactChipMaxVisible).toList();
    final overflow = artifacts.length - visible.length;
    return Wrap(
      key: const Key('workflow-artifact-strip'),
      spacing: md ? 6 : 4,
      runSpacing: 4,
      crossAxisAlignment: WrapCrossAlignment.center,
      children: [
        for (var i = 0; i < visible.length; i++)
          WorkflowArtifactPill(
            artifact: visible[i],
            size: size,
            variant: variant,
            truncateTitle: true,
            enterDelayMs: artifactPillStaggerMs * i,
            onOpen: onOpenArtifact,
          ),
        if (overflow > 0 || truncated)
          Padding(
            key: const Key('workflow-artifact-strip-more'),
            padding: const EdgeInsetsDirectional.only(start: 2, end: 2),
            child: Text(
              s.tf('chatBackgroundResultWorkflowArtifactsMore', {
                'count': truncated && overflow == 0 ? '…' : '$overflow',
              }),
              style: t.monoBase.copyWith(
                  fontSize: t.xs.fontSize,
                  color: c.foregroundSubtlest,
                  fontFeatures: const [FontFeature.tabularFigures()]),
            ),
          ),
      ],
    );
  }
}

/// ArtifactSheetGlyph: a small sheet with a corner badge when the content
/// cannot be previewed. Honest, undecorated.
class ArtifactSheetGlyph extends StatelessWidget {
  const ArtifactSheetGlyph({super.key, this.badge});

  final String? badge;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    Widget line(double h, double wFactor) => FractionallySizedBox(
          widthFactor: wFactor,
          child: Container(
            height: h,
            decoration: BoxDecoration(
                color: c.surfaceHover, borderRadius: BorderRadius.circular(2)),
          ),
        );
    return Stack(
      key: const Key('workflow-artifact-sheet'),
      children: [
        // A fixed-size drawing, scaled down to fit the frame it lands in:
        // the content never overflows, however small the preview area is.
        Center(
          child: FittedBox(
            fit: BoxFit.scaleDown,
            child: SizedBox(
              width: 56,
              height: 74,
              child: Container(
                padding: const EdgeInsets.all(10),
                decoration: BoxDecoration(
                  color: c.card,
                  border: Border.all(color: c.border),
                  borderRadius: BorderRadius.circular(4),
                ),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    line(5, 0.55),
                    const SizedBox(height: 6),
                    line(3, 1),
                    const SizedBox(height: 6),
                    line(3, 1),
                    const SizedBox(height: 6),
                    line(3, 0.7),
                  ],
                ),
              ),
            ),
          ),
        ),
        if (badge != null)
          PositionedDirectional(
            end: 8,
            bottom: 8,
            child: Container(
              key: const Key('workflow-artifact-sheet-badge'),
              padding: const EdgeInsetsDirectional.only(
                  start: 6, end: 6, top: 2, bottom: 2),
              decoration: BoxDecoration(
                  color: c.surfaceHover,
                  borderRadius: BorderRadius.circular(4)),
              child: Text(badge!,
                  style: t.monoBase.copyWith(
                      fontSize: t.xs.fontSize, color: c.foregroundSubtle)),
            ),
          ),
      ],
    );
  }
}

/// Preview content for a tile/row frame; null = the sheet glyph. Previews
/// are thumbnails: the frame is inert (IgnorePointer, excluded from
/// semantics), the whole tile stays the single button.
typedef WorkflowArtifactPreviewBuilder = Widget? Function(
    WorkflowCompletionArtifact artifact);

/// The tile caption row (the pill's syntax exactly: kind icon, title, mono
/// detail, version tail). Shared by tile, row and index line.
class _ArtifactCaption extends StatelessWidget {
  const _ArtifactCaption({
    required this.artifact,
    required this.hover,
    required this.openable,
    required this.detail,
    this.titleStyle,
    this.iconSize = 16,
  });

  final WorkflowCompletionArtifact artifact;
  final bool hover;
  final bool openable;
  final Widget? detail;
  final TextStyle? titleStyle;
  final double iconSize;

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final c = context.colors;
    final t = context.typography;
    final a = artifact;
    final title = artifactDisplayTitle(id: a.id, title: a.title);
    final version = a.version ?? 1;
    final showVersion = version >= 2;
    return Row(
      children: [
        WorkflowArtifactKindIcon(
            kind: a.kind, size: iconSize, color: c.foregroundSubtle),
        const SizedBox(width: 6),
        Expanded(
          child: Text(
            title,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: (titleStyle ?? t.sm).copyWith(color: c.foreground),
          ),
        ),
        if (detail != null) ...[
          const SizedBox(width: 6),
          DefaultTextStyle(
            style: t.monoBase.copyWith(
                fontSize: t.xs.fontSize,
                color: c.foregroundSubtlest,
                fontFeatures: const [FontFeature.tabularFigures()]),
            child: detail!,
          ),
        ],
        if (showVersion || openable) ...[
          const SizedBox(width: 6),
          _ArtifactTail(
            version: version,
            showVersion: showVersion,
            hover: hover,
            openable: openable,
            size: WorkflowArtifactPillSize.sm,
            versionLabel: s.tf('chatToolCallWorkflowRunArtifactsVersion',
                {'version': '$version'}),
            versionTailLabel: s.tf(
                'chatToolCallWorkflowRunArtifactsVersionTail',
                {'version': '$version'}),
          ),
        ],
      ],
    );
  }
}

Widget? _detailWidget(BuildContext context, WorkflowCompletionArtifact a) {
  final s = PaneStrings.of(context);
  final text = artifactDetailText(a,
      itemsCount: (n) =>
          s.plural('chatToolCallWorkflowRunArtifactsPresetItems', n));
  if (text == null) return null;
  final badge = a.kind == WorkflowArtifactKind.file
      ? artifactFileBadge(sourcePath: a.sourcePath, contentType: a.contentType)
      : null;
  if (badge == null) {
    return Text(text,
        key: isArtifactPresetKind(a.kind)
            ? const Key('workflow-run-artifact-items')
            : const Key('workflow-run-artifact-bytes'),
        maxLines: 1,
        overflow: TextOverflow.ellipsis);
  }
  final size = formatArtifactBytes(a.bytes ?? 0);
  return Row(
    mainAxisSize: MainAxisSize.min,
    children: [
      Text(badge, key: const Key('workflow-run-artifact-badge')),
      const Text(' · '),
      Flexible(
        child: Text(size,
            key: const Key('workflow-run-artifact-bytes'),
            maxLines: 1,
            overflow: TextOverflow.ellipsis),
      ),
    ],
  );
}

String _defaultTooltip(BuildContext context, WorkflowArtifactData a) {
  final s = PaneStrings.of(context);
  return '${s.t(artifactKindMessageKey(a.kind))} · ${artifactDisplayTitle(id: a.id, title: a.title)}';
}

String _openLabel(BuildContext context, WorkflowArtifactData a) {
  final s = PaneStrings.of(context);
  return '${s.t('chatToolCallWorkflowRunArtifactsOpen')}: ${artifactDisplayTitle(id: a.id, title: a.title)}';
}

/// WorkflowArtifactTile: one artifact = preview area + caption line. The
/// caption is the pill's syntax; the preview is a thumbnail of the artifact
/// itself, caller-supplied per kind, or the sheet glyph.
class WorkflowArtifactTile extends StatefulWidget {
  const WorkflowArtifactTile({
    super.key,
    required this.artifact,
    this.preview,
    this.onOpen,
    this.enterDelayMs,
    this.tooltip,
  });

  final WorkflowCompletionArtifact artifact;
  final Widget? preview;
  final ValueChanged<String>? onOpen;
  final int? enterDelayMs;
  final String? tooltip;

  @override
  State<WorkflowArtifactTile> createState() => _WorkflowArtifactTileState();
}

class _WorkflowArtifactTileState extends State<WorkflowArtifactTile> {
  bool _hover = false;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final a = widget.artifact;
    final openable = widget.onOpen != null;
    Widget tile = Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        AspectRatio(
          aspectRatio: 16 / 10,
          child: Container(
            key: const Key('workflow-artifact-tile-frame'),
            decoration: BoxDecoration(
              color: c.panel,
              border: Border.all(color: c.border),
              borderRadius: BorderRadius.circular(8),
            ),
            clipBehavior: Clip.antiAlias,
            child: IgnorePointer(
              child: ExcludeSemantics(
                  child: widget.preview ?? const ArtifactSheetGlyph()),
            ),
          ),
        ),
        const SizedBox(height: 6),
        Padding(
          padding: const EdgeInsetsDirectional.only(start: 2, end: 2),
          child: _ArtifactCaption(
            artifact: a,
            hover: _hover,
            openable: openable,
            detail: _detailWidget(context, a),
          ),
        ),
      ],
    );
    tile = _arrive(tile, widget.enterDelayMs);
    tile = Tooltip(
        message: widget.tooltip ?? _defaultTooltip(context, a), child: tile);
    if (!openable) return tile;
    return MouseRegion(
      onEnter: (_) => setState(() => _hover = true),
      onExit: (_) => setState(() => _hover = false),
      child: GestureDetector(
        onTap: () => widget.onOpen!(a.id),
        behavior: HitTestBehavior.opaque,
        child:
            Semantics(button: true, label: _openLabel(context, a), child: tile),
      ),
    );
  }
}

/// WorkflowArtifactRow: the delivery artifact on the completion card and the
/// run side pane — the tile lying on its side. A 160x100 preview frame
/// (136x85 below 380px), then a text column: title one size up, the author's
/// description (3 lines, absent when unwritten), the mono `kind · size`.
class WorkflowArtifactRow extends StatefulWidget {
  const WorkflowArtifactRow({
    super.key,
    required this.artifact,
    this.preview,
    this.onOpen,
    this.enterDelayMs,
    this.tooltip,
  });

  final WorkflowCompletionArtifact artifact;
  final Widget? preview;
  final ValueChanged<String>? onOpen;
  final int? enterDelayMs;
  final String? tooltip;

  @override
  State<WorkflowArtifactRow> createState() => _WorkflowArtifactRowState();
}

class _WorkflowArtifactRowState extends State<WorkflowArtifactRow> {
  bool _hover = false;

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final c = context.colors;
    final t = context.typography;
    final a = widget.artifact;
    final openable = widget.onOpen != null;
    final description = a.description?.trim() ?? '';
    final detailText = artifactDetailText(a,
        itemsCount: (n) =>
            s.plural('chatToolCallWorkflowRunArtifactsPresetItems', n));
    return LayoutBuilder(
      builder: (context, constraints) {
        final narrow = constraints.maxWidth < 380;
        final frameW = narrow ? 136.0 : 160.0;
        final frameH = narrow ? 85.0 : 100.0;
        Widget row = Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Container(
              key: const Key('workflow-artifact-row-frame'),
              width: frameW,
              height: frameH,
              decoration: BoxDecoration(
                color: c.panel,
                border: Border.all(color: c.border),
                borderRadius: BorderRadius.circular(8),
              ),
              clipBehavior: Clip.antiAlias,
              child: IgnorePointer(
                child: ExcludeSemantics(
                    child: widget.preview ?? const ArtifactSheetGlyph()),
              ),
            ),
            const SizedBox(width: 12),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  SizedBox(
                    height: 20,
                    child: _ArtifactCaption(
                      artifact: a,
                      hover: _hover,
                      openable: openable,
                      detail: null,
                      iconSize: 16,
                      titleStyle: t.base.copyWith(fontWeight: FontWeight.w500),
                    ),
                  ),
                  if (description.isNotEmpty)
                    Text(
                      description,
                      key: const Key('workflow-artifact-row-description'),
                      maxLines: 3,
                      overflow: TextOverflow.ellipsis,
                      style: t.sm.copyWith(color: c.foregroundSubtle),
                    ),
                  const SizedBox(height: 2),
                  SizedBox(
                    height: 16,
                    child: Row(
                      key: const Key('workflow-artifact-row-detail'),
                      children: [
                        Text(
                          s.t(artifactKindMessageKey(a.kind)),
                          style: t.monoBase.copyWith(
                              fontSize: t.xs.fontSize,
                              color: c.foregroundSubtlest,
                              fontFeatures: const [
                                FontFeature.tabularFigures()
                              ]),
                        ),
                        if (detailText != null) ...[
                          Text(
                            ' · ',
                            style: t.monoBase.copyWith(
                                fontSize: t.xs.fontSize,
                                color: c.foregroundSubtlest),
                          ),
                          Flexible(
                            child: DefaultTextStyle(
                              style: t.monoBase.copyWith(
                                  fontSize: t.xs.fontSize,
                                  color: c.foregroundSubtlest,
                                  fontFeatures: const [
                                    FontFeature.tabularFigures()
                                  ]),
                              child: _detailWidget(context, a)!,
                            ),
                          ),
                        ],
                      ],
                    ),
                  ),
                ],
              ),
            ),
          ],
        );
        row = _arrive(row, widget.enterDelayMs);
        row = Tooltip(
            message: widget.tooltip ?? _defaultTooltip(context, a), child: row);
        if (!openable) return row;
        return MouseRegion(
          onEnter: (_) => setState(() => _hover = true),
          onExit: (_) => setState(() => _hover = false),
          child: GestureDetector(
            onTap: () => widget.onOpen!(a.id),
            behavior: HitTestBehavior.opaque,
            child: Semantics(
                button: true, label: _openLabel(context, a), child: row),
          ),
        );
      },
    );
  }
}

/// One index line (26px): kind icon, full title, mono detail, version tail.
class _WorkflowArtifactLine extends StatefulWidget {
  const _WorkflowArtifactLine({
    super.key,
    required this.artifact,
    this.onOpen,
    this.enterDelayMs,
    this.tooltip,
  });

  final WorkflowCompletionArtifact artifact;
  final ValueChanged<String>? onOpen;
  final int? enterDelayMs;
  final String? tooltip;

  @override
  State<_WorkflowArtifactLine> createState() => _WorkflowArtifactLineState();
}

class _WorkflowArtifactLineState extends State<_WorkflowArtifactLine> {
  bool _hover = false;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final a = widget.artifact;
    final openable = widget.onOpen != null;
    Widget line = Container(
      height: 26,
      decoration: BoxDecoration(
        color: _hover && openable ? c.surfaceHover : null,
        borderRadius: BorderRadius.circular(6),
      ),
      padding: const EdgeInsetsDirectional.only(start: 6, end: 6),
      child: _ArtifactCaption(
        artifact: a,
        hover: _hover,
        openable: openable,
        detail: _detailWidget(context, a),
        iconSize: 14,
      ),
    );
    line = _arrive(line, widget.enterDelayMs);
    line = Tooltip(
        message: widget.tooltip ?? _defaultTooltip(context, a), child: line);
    if (!openable) return line;
    return MouseRegion(
      onEnter: (_) => setState(() => _hover = true),
      onExit: (_) => setState(() => _hover = false),
      child: GestureDetector(
        onTap: () => widget.onOpen!(a.id),
        behavior: HitTestBehavior.opaque,
        child:
            Semantics(button: true, label: _openLabel(context, a), child: line),
      ),
    );
  }
}

/// The "N more" line: a door, not an artifact. Its arrow never waits for
/// hover (a door has no state mark to yield).
class _WorkflowArtifactMoreLine extends StatefulWidget {
  const _WorkflowArtifactMoreLine({
    super.key,
    required this.folded,
    required this.truncated,
    this.onOpen,
    this.enterDelayMs,
  });

  final int folded;
  final bool truncated;
  final VoidCallback? onOpen;
  final int? enterDelayMs;

  @override
  State<_WorkflowArtifactMoreLine> createState() =>
      _WorkflowArtifactMoreLineState();
}

class _WorkflowArtifactMoreLineState extends State<_WorkflowArtifactMoreLine> {
  bool _hover = false;

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final c = context.colors;
    final t = context.typography;
    final openable = widget.onOpen != null;
    Widget line = Container(
      height: 26,
      decoration: BoxDecoration(
        color: _hover && openable ? c.surfaceHover : null,
        borderRadius: BorderRadius.circular(6),
      ),
      padding: const EdgeInsetsDirectional.only(start: 6, end: 6),
      child: Row(
        children: [
          LucideIcon(LucideGlyph.ellipsis,
              size: 14, color: c.foregroundSubtlest),
          const SizedBox(width: 6),
          Expanded(
            child: Text(
              s.tf('chatToolCallWorkflowCompletionMoreArtifacts',
                  {'count': widget.truncated ? '…' : '${widget.folded}'}),
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: t.sm.copyWith(color: c.foregroundSubtle),
            ),
          ),
          if (openable)
            LucideIcon(LucideGlyph.arrowUpRight,
                size: 12, color: c.foregroundSubtlest),
        ],
      ),
    );
    line = _arrive(line, widget.enterDelayMs);
    line = Tooltip(
        message: s.t('chatToolCallWorkflowOpenRunDetails'), child: line);
    if (!openable) return line;
    return MouseRegion(
      onEnter: (_) => setState(() => _hover = true),
      onExit: (_) => setState(() => _hover = false),
      child: GestureDetector(
        onTap: widget.onOpen,
        behavior: HitTestBehavior.opaque,
        child: Semantics(
            button: true,
            label: s.t('chatToolCallWorkflowOpenRunDetails'),
            child: line),
      ),
    );
  }
}

enum WorkflowArtifactIndexColumns { auto, one }

/// WorkflowArtifactIndex: the remaining artifacts after the delivery row,
/// one line each. Rule: previews are readable or not drawn at all. `auto`
/// flows two columns once the card fits 2 x 220px + the 20px gutter; the
/// side pane passes `one`. A hairline (`rule`) separates it from the
/// delivery row above.
class WorkflowArtifactIndex extends StatelessWidget {
  const WorkflowArtifactIndex({
    super.key,
    required this.artifacts,
    this.columns = WorkflowArtifactIndexColumns.auto,
    this.rule = false,
    this.more = false,
    this.folded = 0,
    this.truncated = false,
    this.firstDelayMs = 0,
    this.onOpenArtifact,
    this.onOpenRun,
    this.tooltipOf,
  });

  final List<WorkflowCompletionArtifact> artifacts;
  final WorkflowArtifactIndexColumns columns;
  final bool rule;

  /// Draw the "N more" door; [folded] is N.
  final bool more;
  final int folded;
  final bool truncated;
  final int firstDelayMs;
  final ValueChanged<String>? onOpenArtifact;
  final VoidCallback? onOpenRun;
  final String Function(WorkflowCompletionArtifact artifact)? tooltipOf;

  @override
  Widget build(BuildContext context) {
    return LayoutBuilder(
      builder: (context, constraints) {
        final twoCol = columns == WorkflowArtifactIndexColumns.auto &&
            constraints.maxWidth >= 460;
        final cellWidth =
            twoCol ? (constraints.maxWidth - 20) / 2 : constraints.maxWidth;
        final cells = <Widget>[
          for (var i = 0; i < artifacts.length; i++)
            SizedBox(
              width: cellWidth,
              child: _WorkflowArtifactLine(
                key: Key('workflow-artifact-line-${artifacts[i].id}'),
                artifact: artifacts[i],
                enterDelayMs: firstDelayMs + artifactPillStaggerMs * i,
                tooltip: tooltipOf?.call(artifacts[i]),
                onOpen: onOpenArtifact,
              ),
            ),
          if (more)
            SizedBox(
              width: cellWidth,
              child: _WorkflowArtifactMoreLine(
                key: const Key('workflow-artifact-more-line'),
                folded: folded,
                truncated: truncated,
                enterDelayMs:
                    firstDelayMs + artifactPillStaggerMs * artifacts.length,
                onOpen: onOpenRun,
              ),
            ),
        ];
        Widget grid = Wrap(
          key: const Key('workflow-artifact-index'),
          spacing: 20,
          children: cells,
        );
        if (rule) {
          grid = Container(
            decoration: BoxDecoration(
              border: Border(
                  top: BorderSide(color: context.domainColors.workflowRule)),
            ),
            padding: const EdgeInsets.only(top: 6),
            child: grid,
          );
        }
        return grid;
      },
    );
  }
}

/// WorkflowCompletionArtifacts: the completion card's artifact section.
/// With a delivery artifact: its row, then the rest as an index behind a
/// hairline. Without one: the index owns the section (no preview is drawn
/// when none is deserved). Caps and the door come from
/// [completionArtifactLayout], the single decision point.
class WorkflowCompletionArtifacts extends StatelessWidget {
  const WorkflowCompletionArtifacts({
    super.key,
    required this.layout,
    required this.artifactsTruncated,
    this.renderPreview,
    this.onOpenArtifact,
    this.onOpenRun,
  });

  final CompletionArtifactLayout layout;
  final bool artifactsTruncated;
  final WorkflowArtifactPreviewBuilder? renderPreview;
  final ValueChanged<String>? onOpenArtifact;
  final VoidCallback? onOpenRun;

  @override
  Widget build(BuildContext context) {
    final primary = layout.primary;
    if (primary == null && layout.lines.isEmpty && !layout.more) {
      return const SizedBox.shrink();
    }
    final hasPrimary = primary != null;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (hasPrimary)
          WorkflowArtifactRow(
            key: const Key('workflow-completion-row'),
            artifact: primary,
            enterDelayMs: artifactPillStaggerMs,
            preview: renderPreview?.call(primary),
            onOpen: onOpenArtifact,
          ),
        if (layout.lines.isNotEmpty || layout.more)
          WorkflowArtifactIndex(
            key: const Key('workflow-completion-index'),
            artifacts: layout.lines,
            rule: hasPrimary,
            more: layout.more,
            folded: layout.folded,
            truncated: artifactsTruncated,
            firstDelayMs: artifactPillStaggerMs * (hasPrimary ? 2 : 1),
            onOpenArtifact: onOpenArtifact,
            onOpenRun: onOpenRun,
          ),
      ],
    );
  }
}
