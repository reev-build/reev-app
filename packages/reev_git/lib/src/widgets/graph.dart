import 'package:flutter/rendering.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../controllers.dart';
import '../graph_layout.dart';
import '../models.dart';
import '../strings.dart';
import 'common.dart';

const _colW = [260.0, 128.0, 112.0, 84.0];
const _tableMin = 760.0;

List<Color> _laneColors(BuildContext context) {
  final c = context.colors;
  return [c.gitDescendant, c.gitRenamed, c.gitAdded, c.gitModified];
}

/// Paints edges and nodes. RULE: graph geometry mirrors in RTL (lane x is
/// flipped so nodes stay aligned with their rows and the graph column sits on
/// the start edge). The same rule applies to any future graph/chart axes.
class GitGraphPainter extends CustomPainter {
  GitGraphPainter({
    required this.layout,
    required this.colors,
    required this.rtl,
    required this.selectedHash,
    required this.hoveredHash,
    required this.background,
  });
  final GitGraphLayout layout;
  final List<Color> colors;
  final bool rtl;
  final String? selectedHash, hoveredHash;
  final Color background;

  double _x(double x, Size s) => rtl ? s.width - x : x;

  @override
  void paint(Canvas canvas, Size size) {
    final focus = hoveredHash ?? selectedHash;
    for (final p in layout.paths) {
      final dim = focus != null && !p.relatedHashes.contains(focus);
      final paint = Paint()
        ..style = PaintingStyle.stroke
        ..strokeWidth = 2
        ..strokeCap = StrokeCap.round
        ..color = colors[p.laneIndex % colors.length].withValues(
          alpha: dim ? 0.35 : 0.95,
        );
      final path = Path()..moveTo(_x(p.fromX, size), p.fromY);
      if (p.isCurve) {
        path.cubicTo(
          _x(p.c1x, size),
          p.c1y,
          _x(p.c2x, size),
          p.c2y,
          _x(p.toX, size),
          p.toY,
        );
      } else {
        path.lineTo(_x(p.toX, size), p.toY);
      }
      canvas.drawPath(path, paint);
    }
    for (final r in layout.rows) {
      final sel = r.commit.hash == selectedHash;
      final color = colors[r.laneIndex % colors.length];
      final c = Offset(_x(r.x, size), r.y);
      if (sel) {
        canvas.drawCircle(
          c,
          5.5,
          Paint()
            ..style = PaintingStyle.stroke
            ..strokeWidth = 1.5
            ..color = color.withValues(alpha: 0.6),
        );
      }
      canvas.drawCircle(c, sel ? 4.25 : 4, Paint()..color = color);
      canvas.drawCircle(
        c,
        sel ? 4.25 : 4,
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = 1.5
          ..color = background,
      );
    }
  }

  @override
  bool shouldRepaint(GitGraphPainter o) =>
      o.layout != layout ||
      o.selectedHash != selectedHash ||
      o.hoveredHash != hoveredHash ||
      o.rtl != rtl ||
      o.colors != colors;
}

class GitGraphPane extends StatefulWidget {
  const GitGraphPane({super.key, required this.controller});
  final GitGraphController controller;
  @override
  State<GitGraphPane> createState() => _GitGraphPaneState();
}

class _GitGraphPaneState extends State<GitGraphPane> {
  final _scroll = ScrollController();
  String? _hover;
  List<GitCommitGraphCommit>? _lastCommits;
  GitGraphLayout? _layout;

  GitGraphController get c => widget.controller;

  @override
  void initState() {
    super.initState();
    _scroll.addListener(() {
      if (_scroll.hasClients &&
          _scroll.position.extentAfter < 96 &&
          c.hasMore &&
          !c.loadingMore)
        c.loadMore();
    });
  }

  @override
  void dispose() {
    _scroll.dispose();
    super.dispose();
  }

  GitGraphLayout _layoutFor(List<GitCommitGraphCommit> commits) {
    if (!identical(commits, _lastCommits)) {
      _lastCommits = commits;
      _layout = layoutGitGraph(commits);
    }
    return _layout!;
  }

  @override
  Widget build(BuildContext context) {
    final strings = GitStrings.of(context);
    c.strings = strings;
    final colors = context.colors;

    return ListenableBuilder(
      listenable: c,
      builder: (context, _) {
        if (c.loading && c.commits.isEmpty) {
          return Center(
            child: Semantics(
              label: strings.t('common.loading'),
              child: const GitSpinner(size: 20),
            ),
          );
        }
        if (c.errorMessage != null && c.commits.isEmpty) {
          return Padding(
            padding: const EdgeInsetsDirectional.all(24),
            child: GitNotice(message: c.errorMessage!, destructive: true),
          );
        }
        if (c.commits.isEmpty) {
          return Column(
            children: [
              _paneHeader(context, strings),
              Expanded(
                child: ReevEmptyState(
                  title: strings.t('gitGraph.empty.title'),
                  icon: Icons.account_tree_outlined,
                  body: strings.t('gitGraph.empty.description'),
                ),
              ),
            ],
          );
        }
        final layout = _layoutFor(c.commits);
        final rtl = Directionality.of(context) == TextDirection.rtl;
        final graphW = layout.width < _colW[0]
            ? _colW[0]
            : layout.width.clamp(_colW[0], 360.0);
        final selected = c.selectedHash == null
            ? null
            : c.commits.where((x) => x.hash == c.selectedHash).firstOrNull;
        return Column(
          children: [
            _paneHeader(context, strings),
            Expanded(
              child: LayoutBuilder(
                builder: (context, box) {
                  final tableW = box.maxWidth < _tableMin
                      ? _tableMin
                      : box.maxWidth;
                  return Scrollbar(
                    controller: _scroll,
                    child: SingleChildScrollView(
                      controller: _scroll,
                      child: SingleChildScrollView(
                        scrollDirection: Axis.horizontal,
                        child: SizedBox(
                          width: tableW,
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.stretch,
                            children: [
                              _header(context, strings),
                              SizedBox(
                                height: layout.height,
                                child: Stack(
                                  children: [
                                    PositionedDirectional(
                                      start: 0,
                                      top: 0,
                                      width: graphW,
                                      height: layout.height,
                                      child: Semantics(
                                        label: strings.t(
                                          'gitGraph.graphAriaLabel',
                                        ),
                                        child: CustomPaint(
                                          painter: GitGraphPainter(
                                            layout: layout,
                                            colors: _laneColors(context),
                                            rtl: rtl,
                                            selectedHash: c.selectedHash,
                                            hoveredHash: _hover,
                                            background: colors.background,
                                          ),
                                        ),
                                      ),
                                    ),
                                    for (final r in layout.rows)
                                      PositionedDirectional(
                                        start: 0,
                                        end: 0,
                                        top: r.y - layout.rowHeight / 2,
                                        height: layout.rowHeight,
                                        child: _row(
                                          context,
                                          strings,
                                          r,
                                          graphW,
                                        ),
                                      ),
                                  ],
                                ),
                              ),
                              if (c.hasMore)
                                Padding(
                                  padding: const EdgeInsetsDirectional.all(8),
                                  child: Center(
                                    child: ReevButton(
                                      label: strings.t(
                                        c.loadingMore
                                            ? 'gitGraph.loadMore.loading'
                                            : 'gitGraph.loadMore',
                                      ),
                                      variant: ReevButtonVariant.secondary,
                                      onPressed: c.loadingMore
                                          ? null
                                          : c.loadMore,
                                    ),
                                  ),
                                ),
                            ],
                          ),
                        ),
                      ),
                    ),
                  );
                },
              ),
            ),
            if (selected != null)
              GitGraphCommitDetail(commit: selected, strings: strings),
          ],
        );
      },
    );
  }

  /// Original pane header: graph icon + title (start), refresh (end), with
  /// room for the dialog's corner close button (original mr-8).
  Widget _paneHeader(BuildContext context, GitStrings strings) {
    final colors = context.colors;
    final t = context.typography;
    return Container(
      padding: const EdgeInsetsDirectional.only(start: 12, end: 12),
      decoration: BoxDecoration(
        color: colors.surface.withValues(alpha: 0.4),
        border: Border(bottom: BorderSide(color: colors.border)),
      ),
      child: Row(
        children: [
          Icon(Icons.account_tree_outlined, size: 14, color: colors.foreground),
          const SizedBox(width: 8),
          Expanded(
            child: Text(
              strings.t('gitGraph.title'),
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: t.base.copyWith(
                fontWeight: FontWeight.w500,
                color: colors.foreground,
              ),
            ),
          ),
          Semantics(
            button: true,
            label: strings.t('gitGraph.refresh'),
            child: Tooltip(
              message: strings.t('gitGraph.refresh'),
              child: InkWell(
                borderRadius: context.shape.lgRadius,
                onTap: c.refreshing ? null : c.refresh,
                child: SizedBox(
                  width: ReevSpacing.minTouchTarget,
                  height: ReevSpacing.minTouchTarget,
                  child: Center(
                    child: c.refreshing
                        ? const GitSpinner()
                        : Icon(
                            Icons.refresh,
                            size: 16,
                            color: colors.foregroundSubtle,
                          ),
                  ),
                ),
              ),
            ),
          ),
          const SizedBox(width: 44),
        ],
      ),
    );
  }

  Widget _header(BuildContext context, GitStrings strings) {
    final colors = context.colors;
    final s = context.typography.sm.copyWith(
      color: colors.foregroundSubtle,
      fontWeight: FontWeight.w600,
    );
    Widget cell(double w, String k) => SizedBox(
      width: w,
      child: Padding(
        padding: const EdgeInsetsDirectional.symmetric(horizontal: 12),
        child: Text(strings.t(k), style: s, maxLines: 1),
      ),
    );
    return Container(
      height: 36,
      decoration: BoxDecoration(
        border: Border(bottom: BorderSide(color: colors.border)),
      ),
      child: Row(
        children: [
          cell(_colW[0], 'gitGraph.column.graph'),
          Expanded(
            child: Padding(
              padding: const EdgeInsetsDirectional.symmetric(horizontal: 12),
              child: Text(strings.t('gitGraph.column.description'), style: s),
            ),
          ),
          cell(_colW[1], 'gitGraph.column.date'),
          cell(_colW[2], 'gitGraph.column.author'),
          cell(_colW[3], 'gitGraph.column.commit'),
        ],
      ),
    );
  }

  Widget _row(
    BuildContext context,
    GitStrings strings,
    GitGraphLayoutRow r,
    double graphW,
  ) {
    final colors = context.colors;
    final t = context.typography;
    final cm = r.commit;
    final sel = cm.hash == c.selectedHash;
    final sub = t.sm.copyWith(color: colors.foregroundSubtle);
    return MouseRegion(
      onEnter: (_) => setState(() => _hover = cm.hash),
      onExit: (_) => setState(() => _hover = null),
      child: Semantics(
        button: true,
        selected: sel,
        child: InkWell(
          onTap: () => c.select(cm.hash),
          child: Container(
            color: sel ? colors.selected : null,
            child: Row(
              children: [
                SizedBox(width: _colW[0]),
                Expanded(
                  child: Padding(
                    padding: const EdgeInsetsDirectional.symmetric(
                      horizontal: 12,
                    ),
                    child: Row(
                      children: [
                        if (cm.parents.length > 1)
                          Padding(
                            padding: const EdgeInsetsDirectional.only(end: 6),
                            child: Icon(
                              Icons.merge,
                              size: 14,
                              color: colors.foregroundSubtle,
                            ),
                          ),
                        for (final ref in cm.refs.take(3))
                          Padding(
                            padding: const EdgeInsetsDirectional.only(end: 6),
                            child: _RefChip(ref: ref),
                          ),
                        Expanded(
                          child: GitBidiText(
                            cm.subject,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: t.base.copyWith(color: colors.foreground),
                          ),
                        ),
                      ],
                    ),
                  ),
                ),
                SizedBox(
                  width: _colW[1],
                  child: Padding(
                    padding: const EdgeInsetsDirectional.symmetric(
                      horizontal: 12,
                    ),
                    child: Text(
                      strings.commitTime(cm.authoredAtMs),
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: sub,
                    ),
                  ),
                ),
                SizedBox(
                  width: _colW[2],
                  child: Padding(
                    padding: const EdgeInsetsDirectional.symmetric(
                      horizontal: 12,
                    ),
                    child: Text(
                      cm.authorName ?? '',
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: sub,
                    ),
                  ),
                ),
                SizedBox(
                  width: _colW[3],
                  child: Padding(
                    padding: const EdgeInsetsDirectional.symmetric(
                      horizontal: 12,
                    ),
                    child: GitCode(
                      cm.hash.length > 7 ? cm.hash.substring(0, 7) : cm.hash,
                      maxLines: 1,
                      style: sub,
                    ),
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

class _RefChip extends StatelessWidget {
  const _RefChip({required this.ref});
  final GitCommitGraphRef ref;
  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final color = switch (ref.kind) {
      GitCommitGraphRefKind.head => colors.gitAdded,
      GitCommitGraphRefKind.branch => colors.gitDescendant,
      GitCommitGraphRefKind.remote => colors.gitRenamed,
      GitCommitGraphRefKind.tag => colors.gitModified,
    };
    return Container(
      constraints: const BoxConstraints(maxWidth: 120),
      padding: const EdgeInsetsDirectional.symmetric(
        horizontal: 6,
        vertical: 1,
      ),
      decoration: BoxDecoration(
        color: color.withValues(alpha: 0.15),
        borderRadius: BorderRadius.circular(6),
        border: Border.all(color: color.withValues(alpha: 0.4)),
      ),
      child: GitCode(
        ref.name,
        maxLines: 1,
        style: context.typography.xs.copyWith(color: colors.foreground),
      ),
    );
  }
}

class GitGraphCommitDetail extends StatelessWidget {
  const GitGraphCommitDetail({
    super.key,
    required this.commit,
    required this.strings,
  });
  final GitCommitGraphCommit commit;
  final GitStrings strings;
  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final t = context.typography;
    return Container(
      constraints: const BoxConstraints(maxHeight: 260),
      decoration: BoxDecoration(
        border: Border(top: BorderSide(color: colors.border)),
      ),
      padding: const EdgeInsetsDirectional.all(16),
      child: SingleChildScrollView(
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            GitLabelValueRow(
              label: strings.t('gitGraph.detail.subject'),
              value: GitBidiText(
                commit.subject,
                maxLines: 3,
                overflow: TextOverflow.ellipsis,
                style: t.base.copyWith(
                  fontWeight: FontWeight.w600,
                  color: colors.foreground,
                ),
              ),
            ),
            GitLabelValueRow(
              label: strings.t('gitGraph.detail.commit'),
              value: GitCode(commit.hash, maxLines: 1),
            ),
            GitLabelValueRow(
              label: strings.t('gitGraph.detail.author'),
              value: Text(
                commit.authorName ?? '',
                style: t.base.copyWith(color: colors.foregroundSubtle),
              ),
            ),
            GitLabelValueRow(
              label: strings.t('gitGraph.detail.date'),
              value: Text(
                strings.commitTime(commit.authoredAtMs),
                style: t.base.copyWith(color: colors.foregroundSubtle),
              ),
            ),
            if (commit.parents.isNotEmpty)
              GitLabelValueRow(
                label: strings.t('gitGraph.detail.parents'),
                value: GitCode(
                  commit.parents
                      .map((p) => p.length > 7 ? p.substring(0, 7) : p)
                      .join(' '),
                  maxLines: 2,
                ),
              ),
          ],
        ),
      ),
    );
  }
}

Future<void> showGitGraphDialog({
  required BuildContext context,
  required GitGraphController controller,
}) {
  final strings = GitStrings.of(context);
  controller.loadInitial();
  final h = MediaQuery.sizeOf(context).height;
  return showReevDialog<void>(
    context: context,
    builder: (ctx) => GitDialog(
      maxWidth: 1024,
      height: (h * 0.78).clamp(0.0, 720.0),
      // Original: title/description are sr-only; the pane draws its own
      // header (icon, title, refresh); close sits in the corner.
      child: Semantics(
        scopesRoute: true,
        explicitChildNodes: true,
        namesRoute: true,
        label: strings.t('gitGraph.title'),
        hint: strings.t('gitGraph.dialogDescription'),
        child: Stack(
          children: [
            Positioned.fill(child: GitGraphPane(controller: controller)),
            PositionedDirectional(
              top: 0,
              end: 0,
              child: IconButton(
                tooltip: strings.t('common.close'),
                constraints: const BoxConstraints(
                  minWidth: ReevSpacing.minTouchTarget,
                  minHeight: ReevSpacing.minTouchTarget,
                ),
                icon: const Icon(Icons.close, size: 16),
                onPressed: () => Navigator.of(ctx).pop(),
              ),
            ),
          ],
        ),
      ),
    ),
  );
}
