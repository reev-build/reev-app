import 'package:flutter/gestures.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'bidi_text.dart';
import 'hit_target.dart';
import 'strings.dart';

/// Side-pane tab kinds the explorer track renders. Other tracks (terminal,
/// browser, git review, subagents, workflow) reuse this strip and supply
/// their own icon via [SidePaneTab.icon].
enum SidePaneTabType { fileManager, codeViewer, diff, git, newTab, other }

class SidePaneTab {
  const SidePaneTab({
    required this.id,
    required this.type,
    required this.title,
    this.icon,
    this.sourcePath,
    this.searchHint = '',
  });
  final String id;
  final SidePaneTabType type;
  final String title;
  final IconData? icon;
  final String? sourcePath;
  final String searchHint;

  IconData get resolvedIcon =>
      icon ??
      switch (type) {
        SidePaneTabType.fileManager => Icons.folder_open,
        SidePaneTabType.git => Icons.difference_outlined,
        SidePaneTabType.diff => Icons.difference_outlined,
        SidePaneTabType.newTab => Icons.insert_drive_file_outlined,
        SidePaneTabType.codeViewer =>
          sourcePath != null ? Icons.description_outlined : Icons.code,
        SidePaneTabType.other => Icons.tab,
      };
}

/// Title fallback chain from getSidePaneTabTitle: file-manager shows the open
/// file title else "Files"; code viewer shows the source title else "Code viewer".
String sidePaneTabTitle(SidePaneTab tab, ExplorerStrings s) {
  if (tab.title.trim().isNotEmpty) return tab.title;
  return switch (tab.type) {
    SidePaneTabType.fileManager => s.fileManagerTitle,
    SidePaneTabType.git => s.tabReview,
    SidePaneTabType.newTab => s.tabNew,
    _ => s.tabCodeViewer,
  };
}

/// Search filter used by the tab overview: title + type hint + path.
bool tabMatchesQuery(SidePaneTab tab, String query, ExplorerStrings s) {
  final q = query.trim().toLowerCase();
  if (q.isEmpty) return true;
  return '${sidePaneTabTitle(tab, s)} ${tab.searchHint} ${tab.sourcePath ?? ''}'
      .toLowerCase()
      .contains(q);
}

enum _TabMenu { close, others, all, moveLeft, moveRight }

/// Tab strip (SidePaneTabTrigger.tsx): 28px triggers, rounded-lg, selected
/// token fill on the active tab, 16px icon, title faded at the end edge when
/// the close button is revealed, close button on active/hover (always shown
/// on touch), diff badge, context menu (close / close others / close all),
/// trailing add + overview buttons. Min width 60, max 156, flexible.
class SidePaneTabBar extends StatelessWidget {
  const SidePaneTabBar({
    super.key,
    required this.tabs,
    required this.activeId,
    required this.strings,
    required this.onActivate,
    required this.onClose,
    this.onCloseOthers,
    this.onCloseAll,
    this.onAdd,
    this.onOverview,
    this.onReorder,
  });
  final List<SidePaneTab> tabs;
  final String? activeId;
  final ExplorerStrings strings;
  final ValueChanged<String> onActivate;
  final ValueChanged<String> onClose;
  final ValueChanged<String>? onCloseOthers;
  final VoidCallback? onCloseAll;
  final VoidCallback? onAdd;
  final VoidCallback? onOverview;

  /// Moves [id] to where [overId] sits. Null leaves the strip undraggable, which
  /// is what a host that cannot reorder wants rather than a drag that does
  /// nothing (reference reorderSidePaneTab, workspaceSidePane.ts:2399-2420 @
  /// REEV archive 2026-12-01, copy c7735821).
  final void Function(String id, String overId)? onReorder;

  /// The menu's move-left / move-right for tab [i], or null at the end it
  /// cannot go past. "Left" is what the user sees: the strip follows the text
  /// direction, so in a right-to-left strip the tab to a tab's left is the next
  /// one in the order. The move is the same splice a drag ends in, onto the
  /// neighbour the tab is stepping over.
  VoidCallback? _moveToward(BuildContext context, int i, {required bool left}) {
    final reorder = onReorder;
    if (reorder == null) return null;
    final rtl = Directionality.of(context) == TextDirection.rtl;
    final step = (left != rtl) ? -1 : 1;
    final to = i + step;
    if (to < 0 || to >= tabs.length) return null;
    return () => reorder(tabs[i].id, tabs[to].id);
  }

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final h = _tabHeight(context);
    return Container(
      height: h + 12,
      padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 6),
      decoration: BoxDecoration(
        border: Border(bottom: BorderSide(color: colors.border)),
      ),
      child: Row(
        children: [
          Expanded(
            child: _ScrollableStrip(
              tabs: tabs,
              activeId: activeId,
              onReorder: onReorder,
              builder: (i) => SidePaneTabTrigger(
                tab: tabs[i],
                strings: strings,
                active: tabs[i].id == activeId,
                canCloseOthers: tabs.length > 1,
                onActivate: () => onActivate(tabs[i].id),
                onClose: () => onClose(tabs[i].id),
                onCloseOthers: () => onCloseOthers?.call(tabs[i].id),
                onCloseAll: onCloseAll,
                onMoveLeft: _moveToward(context, i, left: true),
                onMoveRight: _moveToward(context, i, left: false),
                showMove: onReorder != null && tabs.length > 1,
              ),
            ),
          ),
          if (onAdd != null)
            _BarBtn(icon: Icons.add, tooltip: strings.tabAdd, onTap: onAdd),
          if (onOverview != null)
            _BarBtn(
              icon: Icons.keyboard_double_arrow_down,
              tooltip: strings.tabOverview,
              onTap: onOverview,
            ),
        ],
      ),
    );
  }
}

/// Horizontal tab list. When more tabs exist past an edge, that edge fades out
/// so a cut tab never reads as a clipped label. The active tab is scrolled
/// into view.
class _ScrollableStrip extends StatefulWidget {
  const _ScrollableStrip({
    required this.tabs,
    required this.activeId,
    required this.builder,
    this.onReorder,
  });
  final List<SidePaneTab> tabs;
  final String? activeId;
  final Widget Function(int) builder;
  final void Function(String id, String overId)? onReorder;
  @override
  State<_ScrollableStrip> createState() => _ScrollableStripState();
}

/// How long a tab takes to slide into its new place, and on what curve. The
/// copy's sortable item carries `transition: 200ms ease`
/// (SidePaneTabTrigger.tsx:91 @ REEV archive 2026-12-01, copy c7735821), so the
/// tabs a dragged tab passes slide instead of jumping. There is no drop
/// animation to match: the overlay sets `dropAnimation={null}`
/// (AnimatedSidePanePanel.tsx:1158 @ the same copy).
const sidePaneTabSettleDuration = Duration(milliseconds: 200);
const sidePaneTabSettleCurve = Curves.ease;

class _ScrollableStripState extends State<_ScrollableStrip>
    with SingleTickerProviderStateMixin {
  final _controller = ScrollController();
  final _keys = <String, GlobalKey>{};
  late final AnimationController _settle = AnimationController(
    vsync: this,
    duration: sidePaneTabSettleDuration,
    value: 1,
  );
  // Where each tab is sliding from and to. A change of landing target starts a
  // new slide from wherever the tabs are at that moment, so a drag that passes
  // several tabs keeps moving instead of snapping back to rest on each change.
  Map<String, double> _offsetFrom = const {};
  Map<String, double> _offsetTo = const {};

  // The tab being dragged, how far it has moved, and the tab it would land on.
  // Rects come from the per-tab keys the strip already keeps, so nothing has to
  // be measured ahead of time and a scroll during the drag is still read right.
  String? _dragId;
  double _dragDx = 0;
  String? _overId;
  double _accumulated = 0;
  // The dragged tab's width, taken once when the drag starts: a strip that
  // scrolls can unmount the tab's own box mid-drag, and the tabs stepping aside
  // still need the number.
  double _dragWidth = 0;

  Rect? _rectOf(String id) {
    final ctx = _keys[id]?.currentContext;
    if (ctx == null) return null;
    final box = ctx.findRenderObject() as RenderBox?;
    if (box == null || !box.hasSize) return null;
    return box.localToGlobal(Offset.zero) & box.size;
  }

  String? _tabAt(double globalX) {
    String? best;
    var bestDistance = double.infinity;
    for (final t in widget.tabs) {
      final r = _rectOf(t.id);
      if (r == null) continue;
      if (globalX >= r.left && globalX <= r.right) return t.id;
      final d = (r.center.dx - globalX).abs();
      if (d < bestDistance) {
        bestDistance = d;
        best = t.id;
      }
    }
    return best;
  }

  void _dragStart(String id) {
    setState(() {
      _dragId = id;
      _dragDx = 0;
      _overId = id;
      _dragWidth = _rectOf(id)?.width ?? 0;
    });
    _retarget();
  }

  void _dragUpdate(String id, double dx, double globalX) {
    setState(() {
      _dragId = id;
      _dragDx = dx;
      _overId = _tabAt(globalX);
    });
    _retarget();
  }

  void _dragEnd(String id) {
    final over = _overId;
    setState(() {
      _dragId = null;
      _dragDx = 0;
      _overId = null;
    });
    _retarget();
    // Nothing to say when the tab landed on itself: the copy returns the same
    // state for a same-id or unknown-id move (workspaceSidePane.ts:2404-2412).
    if (over != null && over != id) widget.onReorder?.call(id, over);
  }

  void _dragCancel() {
    setState(() {
      _dragId = null;
      _dragDx = 0;
      _overId = null;
    });
    _retarget();
  }

  /// The tab's own drag surface. The copy puts its sortable listeners on the tab
  /// itself, so there is no handle (SidePaneTabTrigger.tsx:77-84, :110-140 @
  /// REEV archive 2026-12-01, copy c7735821), and it activates at 4 logical
  /// pixels (AnimatedSidePanePanel.tsx:560-565). Winning the arena at that
  /// distance is also what keeps a drag from also activating the tab, which the
  /// copy has to do by hand with its wasDraggingRef.
  Widget _dragSurface(String id, Widget child) {
    if (widget.onReorder == null) return child;
    return RawGestureDetector(
      behavior: HitTestBehavior.translucent,
      gestures: <Type, GestureRecognizerFactory>{
        HorizontalDragGestureRecognizer:
            GestureRecognizerFactoryWithHandlers<HorizontalDragGestureRecognizer>(
          () => HorizontalDragGestureRecognizer(debugOwner: this),
          (r) {
            r
              ..onStart = (_) {
                _accumulated = 0;
                _dragStart(id);
              }
              ..onUpdate = (d) {
                _accumulated += d.delta.dx;
                _dragUpdate(id, _accumulated, d.globalPosition.dx);
              }
              ..onEnd = (_) {
                _accumulated = 0;
                _dragEnd(id);
              }
              ..onCancel = () {
                _accumulated = 0;
                _dragCancel();
              };
          },
        ),
      },
      child: child,
    );
  }

  /// Where tab [id] belongs: the dragged tab follows the pointer, and the tabs
  /// it is passing step aside by its width so the gap it will land in is visible
  /// before the release (the copy's sortable transforms).
  double _targetFor(String id) {
    final from = _dragId;
    if (from == null) return 0;
    if (id == from) return 0;
    final over = _overId;
    if (over == null || over == from) return 0;
    final fromI = widget.tabs.indexWhere((t) => t.id == from);
    final toI = widget.tabs.indexWhere((t) => t.id == over);
    if (fromI < 0 || toI < 0 || fromI == toI) return 0;
    final width = _dragWidth + 2;
    final i = widget.tabs.indexWhere((t) => t.id == id);
    if (i < 0) return 0;
    if (fromI < toI && i > fromI && i <= toI) return -width;
    if (fromI > toI && i >= toI && i < fromI) return width;
    return 0;
  }

  /// Where tab [id] is drawn right now, between the offset it started from and
  /// the one it is heading to, on the copy's curve.
  double _renderedOffset(String id) {
    final from = _offsetFrom[id] ?? 0;
    final to = _offsetTo[id] ?? 0;
    if (from == to) return to;
    final p = sidePaneTabSettleCurve.transform(_settle.value.clamp(0.0, 1.0));
    return from + (to - from) * p;
  }

  /// Point every tab at its new resting offset and slide it there, starting
  /// from wherever it is drawn at this instant.
  void _retarget() {
    final to = <String, double>{};
    final from = <String, double>{};
    var moving = false;
    for (final t in widget.tabs) {
      to[t.id] = _targetFor(t.id);
      from[t.id] = _renderedOffset(t.id);
      if ((to[t.id]! - from[t.id]!).abs() > 0.01) moving = true;
    }
    setState(() {
      _offsetFrom = from;
      _offsetTo = to;
    });
    if (moving) {
      _settle.forward(from: 0);
    } else {
      _settle.value = 1;
    }
  }

  @override
  void initState() {
    super.initState();
    _controller.addListener(() => setState(() {}));
    _settle.addListener(() {
      if (mounted) setState(() {});
    });
    WidgetsBinding.instance.addPostFrameCallback((_) => _reveal());
  }

  @override
  void didUpdateWidget(_ScrollableStrip old) {
    super.didUpdateWidget(old);
    if (old.activeId != widget.activeId) {
      WidgetsBinding.instance.addPostFrameCallback((_) => _reveal());
    }
  }

  void _reveal() {
    final ctx = _keys[widget.activeId]?.currentContext;
    if (ctx != null && mounted) Scrollable.ensureVisible(ctx, alignment: 0.5);
  }

  @override
  void dispose() {
    _controller.dispose();
    _settle.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final pos = _controller.hasClients ? _controller.position : null;
    final moreStart = pos != null && pos.pixels > 1;
    final moreEnd = pos != null ? pos.pixels < pos.maxScrollExtent - 1 : false;
    final list = ListView.separated(
      controller: _controller,
      scrollDirection: Axis.horizontal,
      itemCount: widget.tabs.length,
      separatorBuilder: (_, _) => const SizedBox(width: 2),
      itemBuilder: (_, i) {
        final id = widget.tabs[i].id;
        return KeyedSubtree(
          key: _keys.putIfAbsent(id, GlobalKey.new),
          child: AnimatedBuilder(
            animation: _settle,
            builder: (_, child) => Transform.translate(
              offset: Offset(_renderedOffset(id), 0),
              child: child,
            ),
            // The dragged tab is drawn once, floating above the strip (see the
            // overlay below), so the list's own copy must not paint under the
            // tabs it is passing.
            child: Opacity(
              opacity: _dragId == id ? 0 : 1,
              child: _dragSurface(id, widget.builder(i)),
            ),
          ),
        );
      },
    );
    // The copy's tab sensor activates after 4 logical pixels
    // (AnimatedSidePanePanel.tsx:560-565 @ REEV archive 2026-12-01, copy
    // c7735821), not the platform's touch slop: small enough that a long-press
    // with a finger's drift still opens the tab menu. Scoping it here keeps the
    // number with the strip that depends on it.
    final dragIndex =
        _dragId == null ? -1 : widget.tabs.indexWhere((t) => t.id == _dragId);
    final dragRect = _dragId == null ? null : _rectOf(_dragId!);
    final self = context.findRenderObject() as RenderBox?;
    final dragOrigin = (dragRect != null && self != null && self.hasSize)
        ? self.globalToLocal(dragRect.topLeft)
        : null;
    return MediaQuery(
      data: MediaQuery.of(context)
          .copyWith(gestureSettings: const DeviceGestureSettings(touchSlop: 4)),
      child: Stack(
        children: [
          ShaderMask(
      blendMode: BlendMode.dstIn,
      shaderCallback: (r) {
        // 8px fully hidden, then a 28px ramp, so no sliver shows beside the buttons.
        final e = (8.0 / r.width).clamp(0.0, 0.1);
        final f = (36.0 / r.width).clamp(0.0, 0.4);
        const solid = Color(0xFFFFFFFF), clear = Color(0x00FFFFFF);
        return LinearGradient(
          begin: AlignmentDirectional.centerStart,
          end: AlignmentDirectional.centerEnd,
          colors: [
            moreStart ? clear : solid,
            moreStart ? clear : solid,
            solid,
            solid,
            moreEnd ? clear : solid,
            moreEnd ? clear : solid,
          ],
          stops: [0, e, f, 1 - f, 1 - e, 1],
        ).createShader(r, textDirection: Directionality.of(context));
      },
      child: list,
          ),
          // The copy lifts the dragged tab into a DragOverlay (zIndex 10,
          // opacity 0.85, AnimatedSidePanePanel.tsx:1157-1167 @ REEV archive
          // 2026-12-01, copy c7735821). Same idea here: the tab being dragged is
          // painted once, above its neighbours, following the pointer.
          if (dragIndex >= 0 && dragOrigin != null && dragRect != null)
            Positioned(
              left: dragOrigin.dx + _dragDx,
              top: dragOrigin.dy,
              width: dragRect.width,
              height: dragRect.height,
              child: IgnorePointer(
                // The floating copy is decoration: the tab itself is still in
                // the strip, so a second semantics node would read the label
                // twice.
                child: ExcludeSemantics(
                  // Opaque, not translucent: the copy's overlay is a whole tab
                  // over the strip (SidePaneTabDragOverlay), and a see-through
                  // copy prints its label on top of the tab it is passing.
                  child: DecoratedBox(
                    decoration: BoxDecoration(
                      color: context.colors.surface,
                      borderRadius: context.shape.lgRadius,
                      boxShadow: [
                        BoxShadow(
                          color: context.colors.foreground.withValues(alpha: 0.18),
                          blurRadius: 8,
                          offset: const Offset(0, 2),
                        ),
                      ],
                    ),
                    child: widget.builder(dragIndex),
                  ),
                ),
              ),
            ),
        ],
      ),
    );
  }
}

double _tabHeight(BuildContext context) {
  final s = MediaQuery.textScalerOf(context).scale(14) * 1.45 + 6;
  return s > 28 ? s : 28;
}

class _BarBtn extends StatelessWidget {
  const _BarBtn({required this.icon, required this.tooltip, this.onTap});
  final IconData icon;
  final String tooltip;
  final VoidCallback? onTap;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return MinHitTarget(
      minSize: 48,
      child: Tooltip(
        message: tooltip,
        child: Semantics(
          button: true,
          label: tooltip,
          child: InkWell(
            onTap: onTap,
            borderRadius: context.shape.lgRadius,
            child: SizedBox(
              width: 28,
              height: 28,
              child: Icon(icon, size: 16, color: c.foregroundSubtle),
            ),
          ),
        ),
      ),
    );
  }
}

class SidePaneTabTrigger extends StatefulWidget {
  const SidePaneTabTrigger({
    super.key,
    required this.tab,
    required this.strings,
    required this.active,
    required this.onActivate,
    required this.onClose,
    this.onCloseOthers,
    this.onCloseAll,
    this.canCloseOthers = true,
    this.onMoveLeft,
    this.onMoveRight,
    this.showMove = false,
  });
  final SidePaneTab tab;
  final ExplorerStrings strings;
  final bool active;
  final bool canCloseOthers;
  final VoidCallback onActivate;
  final VoidCallback onClose;
  final VoidCallback? onCloseOthers;
  final VoidCallback? onCloseAll;

  /// The accessible equivalent of a drag: two menu entries that move the tab one
  /// place. They are listed when [showMove] is set (the host can reorder and
  /// there is more than one tab) and disabled at the end the tab cannot pass,
  /// which is a null callback.
  final VoidCallback? onMoveLeft;
  final VoidCallback? onMoveRight;
  final bool showMove;

  @override
  State<SidePaneTabTrigger> createState() => _SidePaneTabTriggerState();
}

class _SidePaneTabTriggerState extends State<SidePaneTabTrigger> {
  bool _hover = false;

  Future<void> _menu(Offset at) async {
    final colors = context.colors;
    final s = widget.strings;
    final box = Overlay.of(context).context.findRenderObject()! as RenderBox;
    final style = context.typography.base.copyWith(color: colors.foreground);
    final v = await showMenu<_TabMenu>(
      context: context,
      position: RelativeRect.fromRect(
        Rect.fromPoints(at, at),
        Offset.zero & box.size,
      ),
      color: colors.menu,
      elevation: 0,
      shape: RoundedRectangleBorder(
        borderRadius: context.shape.xlRadius,
        side: BorderSide(color: context.glass.surfaceBorder),
      ),
      items: [
        PopupMenuItem(
          value: _TabMenu.close,
          height: 36,
          child: Text(s.tabClose, style: style),
        ),
        PopupMenuItem(
          value: _TabMenu.others,
          enabled: widget.canCloseOthers,
          height: 36,
          child: Text(s.tabCloseOthers, style: style),
        ),
        PopupMenuItem(
          value: _TabMenu.all,
          height: 36,
          child: Text(s.tabCloseAll, style: style),
        ),
        if (widget.showMove) ...[
          PopupMenuItem(
            value: _TabMenu.moveLeft,
            enabled: widget.onMoveLeft != null,
            height: 36,
            child: Text(s.tabMoveLeft, style: style),
          ),
          PopupMenuItem(
            value: _TabMenu.moveRight,
            enabled: widget.onMoveRight != null,
            height: 36,
            child: Text(s.tabMoveRight, style: style),
          ),
        ],
      ],
    );
    switch (v) {
      case _TabMenu.close:
        widget.onClose();
      case _TabMenu.others:
        widget.onCloseOthers?.call();
      case _TabMenu.all:
        widget.onCloseAll?.call();
      case _TabMenu.moveLeft:
        widget.onMoveLeft?.call();
      case _TabMenu.moveRight:
        widget.onMoveRight?.call();
      case null:
        break;
    }
  }

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final t = context.typography;
    final s = widget.strings;
    final title = sidePaneTabTitle(widget.tab, s);
    final isDiff = widget.tab.type == SidePaneTabType.diff;
    final closeVisible = widget.active || _hover;
    final h = _tabHeight(context);
    // Touch has no hover: inactive close is always shown there.
    final touch = defaultTargetPlatformIsTouch(context);
    final showClose = closeVisible || touch;

    final content = Row(
      children: [
        SizedBox(
          width: 16,
          child: Icon(
            widget.tab.resolvedIcon,
            size: 14,
            color: colors.foregroundSubtle,
          ),
        ),
        const SizedBox(width: 4),
        Expanded(
          child: Row(
            children: [
              Expanded(
                child: BidiName(
                  title,
                  style: t.base.copyWith(
                    fontWeight: FontWeight.w500,
                    color: widget.active || _hover
                        ? colors.foreground
                        : colors.foregroundSubtle,
                  ),
                ),
              ),
              if (isDiff) ...[
                const SizedBox(width: 2),
                Container(
                  padding: const EdgeInsets.symmetric(horizontal: 4),
                  decoration: BoxDecoration(
                    color: colors.surface,
                    borderRadius: BorderRadius.circular(999),
                    border: Border.all(color: colors.border),
                  ),
                  child: Text(
                    s.tabDiff,
                    style: t.xs.copyWith(
                      color: colors.foregroundSubtle,
                      height: 1.3,
                    ),
                  ),
                ),
              ],
            ],
          ),
        ),
      ],
    );

    return MinHitTarget(
      minSize: 48,
      child: MouseRegion(
        onEnter: (_) => setState(() => _hover = true),
        onExit: (_) => setState(() => _hover = false),
        child: GestureDetector(
          onSecondaryTapDown: (d) => _menu(d.globalPosition),
          onLongPressStart: (d) => _menu(d.globalPosition),
          onTertiaryTapUp: (_) => widget.onClose(),
          child: Semantics(
            selected: widget.active,
            button: true,
            label: title,
            // GestureDetector exposes onLongPress but not onLongPressStart: without this the
            // tab menu (close, etc.) is unreachable with TalkBack/VoiceOver.
            onLongPress: () {
              final box = context.findRenderObject() as RenderBox?;
              if (box != null) {
                _menu(box.localToGlobal(box.size.center(Offset.zero)));
              }
            },
            child: ConstrainedBox(
              constraints: const BoxConstraints(minWidth: 60, maxWidth: 156),
              child: IntrinsicWidth(
                child: Material(
                  color: widget.active
                      ? colors.selected
                      : (_hover ? colors.hover : const Color(0x00000000)),
                  borderRadius: context.shape.lgRadius,
                  child: InkWell(
                    borderRadius: context.shape.lgRadius,
                    onTap: widget.onActivate,
                    child: SizedBox(
                      height: h,
                      child: Stack(
                        alignment: AlignmentDirectional.centerStart,
                        children: [
                          Padding(
                            padding: EdgeInsetsDirectional.only(
                              start: 6,
                              end: showClose ? 26 : 8,
                            ),
                            child: content,
                          ),
                          if (showClose)
                            PositionedDirectional(
                              end: 4,
                              child: Tooltip(
                                message: s.tabClose,
                                child: MinHitTarget(
                                  minSize: 48,
                                  child: InkWell(
                                    onTap: widget.onClose,
                                    borderRadius: context.shape.mdRadius,
                                    child: SizedBox(
                                      width: 20,
                                      height: 20,
                                      child: Icon(
                                        Icons.close,
                                        size: 12,
                                        color: colors.foregroundSubtle,
                                      ),
                                    ),
                                  ),
                                ),
                              ),
                            ),
                        ],
                      ),
                    ),
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

bool defaultTargetPlatformIsTouch(BuildContext context) {
  final p = Theme.of(context).platform;
  return p == TargetPlatform.android || p == TargetPlatform.iOS;
}

/// Tab overview popover content (SidePaneTabOverview.tsx): search field, then
/// "Open tabs" and "Recently closed tabs" groups (320px wide, menu token).
class SidePaneTabOverview extends StatefulWidget {
  const SidePaneTabOverview({
    super.key,
    required this.openTabs,
    required this.closedTabs,
    required this.strings,
    required this.onSelectOpen,
    required this.onReopen,
    required this.onCloseOpen,
    this.activeId,
  });
  final List<SidePaneTab> openTabs;
  final List<SidePaneTab> closedTabs;
  final ExplorerStrings strings;
  final String? activeId;
  final ValueChanged<String> onSelectOpen;
  final ValueChanged<String> onReopen;
  final ValueChanged<String> onCloseOpen;

  @override
  State<SidePaneTabOverview> createState() => _SidePaneTabOverviewState();
}

class _SidePaneTabOverviewState extends State<SidePaneTabOverview> {
  String _q = '';
  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final t = context.typography;
    final s = widget.strings;
    final open = widget.openTabs
        .where((x) => tabMatchesQuery(x, _q, s))
        .toList();
    final closed = widget.closedTabs
        .where((x) => tabMatchesQuery(x, _q, s))
        .toList();

    Widget group(
      String title,
      List<SidePaneTab> tabs,
      void Function(String) tap, {
      void Function(String)? close,
    }) {
      if (tabs.isEmpty) return const SizedBox.shrink();
      return Container(
        padding: const EdgeInsets.all(4),
        decoration: BoxDecoration(
          border: Border(bottom: BorderSide(color: colors.border)),
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 8),
              child: Text(
                title,
                style: t.base.copyWith(
                  fontWeight: FontWeight.w500,
                  color: colors.foregroundSubtle,
                ),
              ),
            ),
            for (final tab in tabs)
              InkWell(
                key: ValueKey('overview-${tab.id}'),
                borderRadius: context.shape.mdRadius,
                onTap: () => tap(tab.id),
                child: Container(
                  constraints: const BoxConstraints(minHeight: 32),
                  padding: const EdgeInsets.symmetric(
                    horizontal: 8,
                    vertical: 4,
                  ),
                  decoration: BoxDecoration(
                    color: tab.id == widget.activeId ? colors.selected : null,
                    borderRadius: context.shape.mdRadius,
                  ),
                  child: Row(
                    children: [
                      Icon(
                        tab.resolvedIcon,
                        size: 16,
                        color: colors.foregroundSubtle,
                      ),
                      const SizedBox(width: 8),
                      Expanded(
                        child: BidiName(
                          sidePaneTabTitle(tab, s),
                          style: t.base.copyWith(
                            fontWeight: FontWeight.w500,
                            color: colors.foreground,
                          ),
                        ),
                      ),
                      if (close != null)
                        MinHitTarget(
                          minSize: 48,
                          child: Tooltip(
                            message: s.tabClose,
                            child: Semantics(
                              button: true,
                              label: s.tabClose,
                              child: InkWell(
                                onTap: () => close(tab.id),
                                child: SizedBox(
                                  width: 20,
                                  height: 20,
                                  child: Icon(
                                    Icons.close,
                                    size: 12,
                                    color: colors.foregroundSubtle,
                                  ),
                                ),
                              ),
                            ),
                          ),
                        ),
                    ],
                  ),
                ),
              ),
          ],
        ),
      );
    }

    return Container(
      width: 288,
      constraints: const BoxConstraints(maxHeight: 400),
      decoration: BoxDecoration(
        color: colors.menu,
        borderRadius: context.shape.xlRadius,
        border: Border.all(color: context.glass.surfaceBorder),
      ),
      clipBehavior: Clip.antiAlias,
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Container(
            padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 4),
            decoration: BoxDecoration(
              border: Border(bottom: BorderSide(color: colors.border)),
            ),
            child: Row(
              children: [
                Icon(Icons.search, size: 16, color: colors.foregroundSubtlest),
                const SizedBox(width: 8),
                Expanded(
                  child: TextField(
                    onChanged: (v) => setState(() => _q = v),
                    style: t.base.copyWith(color: colors.foreground),
                    decoration: InputDecoration(
                      isDense: true,
                      border: InputBorder.none,
                      hintText: s.tabSearch,
                      hintStyle: t.base.copyWith(
                        color: colors.foregroundSubtlest,
                      ),
                      contentPadding: const EdgeInsets.symmetric(vertical: 8),
                    ),
                  ),
                ),
              ],
            ),
          ),
          Flexible(
            child: SingleChildScrollView(
              child: Column(
                children: [
                  group(
                    s.tabsOpen,
                    open,
                    widget.onSelectOpen,
                    close: widget.onCloseOpen,
                  ),
                  group(s.tabsRecentlyClosed, closed, widget.onReopen),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}
