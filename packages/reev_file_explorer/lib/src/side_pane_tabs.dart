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

enum _TabMenu { close, others, all }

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
              builder: (i) => SidePaneTabTrigger(
                tab: tabs[i],
                strings: strings,
                active: tabs[i].id == activeId,
                canCloseOthers: tabs.length > 1,
                onActivate: () => onActivate(tabs[i].id),
                onClose: () => onClose(tabs[i].id),
                onCloseOthers: () => onCloseOthers?.call(tabs[i].id),
                onCloseAll: onCloseAll,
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
  });
  final List<SidePaneTab> tabs;
  final String? activeId;
  final Widget Function(int) builder;
  @override
  State<_ScrollableStrip> createState() => _ScrollableStripState();
}

class _ScrollableStripState extends State<_ScrollableStrip> {
  final _controller = ScrollController();
  final _keys = <String, GlobalKey>{};

  @override
  void initState() {
    super.initState();
    _controller.addListener(() => setState(() {}));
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
      itemBuilder: (_, i) => KeyedSubtree(
        key: _keys.putIfAbsent(widget.tabs[i].id, GlobalKey.new),
        child: widget.builder(i),
      ),
    );
    return ShaderMask(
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
  });
  final SidePaneTab tab;
  final ExplorerStrings strings;
  final bool active;
  final bool canCloseOthers;
  final VoidCallback onActivate;
  final VoidCallback onClose;
  final VoidCallback? onCloseOthers;
  final VoidCallback? onCloseAll;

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
      ],
    );
    switch (v) {
      case _TabMenu.close:
        widget.onClose();
      case _TabMenu.others:
        widget.onCloseOthers?.call();
      case _TabMenu.all:
        widget.onCloseAll?.call();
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
