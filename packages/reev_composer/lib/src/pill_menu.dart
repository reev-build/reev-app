import 'package:material_ui/material_ui.dart';
import 'lucide_brain.dart';
import 'package:reev_design/reev_design.dart';

/// Provider / model menu: current label + chevron trigger; the popup lists
/// options as plain rows on one panel (selected = subtle highlight + check).
/// Width and height are capped; the list scrolls, the footer stays.
/// Fixed popup width cap (logical px).
const double _menuWidth = 260;

class ComposerPillMenu<T> extends StatelessWidget {
  const ComposerPillMenu({
    super.key,
    this.options,
    this.sections,
    required this.selected,
    required this.onSelected,
    required this.semanticLabel,
    this.triggerLabel,
    this.triggerSuffix,
    this.labelStyle,
    this.suffixStyle,
    this.chevronSize = 18,
    this.collapsed = false,
    this.collapsedColor,
    this.compact = false,
    this.compactIcon,
    this.menuKey,
    this.onOpened,
    this.drillDown = false,
    this.footer,
    this.searchHint,
    this.searchEmptyText,
    this.searchClearLabel,
    this.fixed = false,
  }) : assert(options != null || sections != null);

  /// A single value with nothing to choose: the trigger draws its label with
  /// no chevron and no menu at all (report row 39). Reference
  /// ThoughtLevelCycleControl.tsx:112-125, :214-243 @82a618d4 - a one-entry
  /// control renders a plain span (`data-thought-level-fixed`), never a Select
  /// with an arrow, because there is no state for it to switch.
  final bool fixed;

  /// Lets the host open this menu from elsewhere (the model-config banner's
  /// action opens the model menu, so the level rows are one tap away).
  final GlobalKey<PopupMenuButtonState<T>>? menuKey;

  /// Fired when the menu opens: the host refreshes its model catalog there, so
  /// a level saved in the model editor shows up without an app restart.
  final VoidCallback? onOpened;
  /// Focused home composer: the trigger shrinks to a cube icon plus a green
  /// bar (old app). Still opens the same menu.
  final bool collapsed;

  /// Icon-only form: the row has no room for the trigger's word
  /// (reference useComposerToolbarFit collapses the effort control to an
  /// icon before a model name is ever cut).
  final bool compact;

  /// Drawn in [compact]; defaults to the brain glyph the reference uses for
  /// the thought control.
  final Widget? compactIcon;
  final Color? collapsedColor;
  /// Dimmer text after the label (the model switcher's thought level, "On").
  final String? triggerSuffix;
  final TextStyle? labelStyle;
  final TextStyle? suffixStyle;
  final double chevronSize;
  final String? triggerLabel;

  /// Flat rows (one unlabelled block). Use [sections] for provider groups.
  final List<ReevOption<T>>? options;

  /// Popup content: one block per provider (header = provider name) plus any
  /// unlabelled action rows. Thinking levels are a separate pill, not a row.
  final List<ReevOptionSection<T>>? sections;

  /// Two levels: the first shows one row per labelled section (the providers);
  /// choosing one swaps the menu for that section's rows under a back row.
  /// Ignored when there are fewer than two labelled sections.
  final bool drillDown;

  /// Row pinned to the bottom of the popup at every level ("Manage models").
  final ReevOption<T>? footer;

  /// Row 17: the reference's model menu carries a search field over the list
  /// with a clear button and an empty state (ComposerModelMenu.tsx:225-290
  /// @82a618d4, chat.toolbar.model.searchPlaceholder / .empty). Null keeps the
  /// menu a plain list; the strings come from the catalog, never from Dart.
  final String? searchHint, searchEmptyText, searchClearLabel;
  final T selected;
  final ValueChanged<T> onSelected;
  final String semanticLabel;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final type = context.typography;
    final blocks = sections ?? [ReevOptionSection<T>(options: options!)];
    final all = [for (final s in blocks) ...s.options];
    final current = all.firstWhere((o) => o.value == selected, orElse: () => all.first);
    // Cap the popup to the room above the composer card and open ABOVE it:
    // the pill sits inside the card, so a menu that starts at the trigger
    // would cover the input and the chips. A long catalog scrolls inside.
    final media = MediaQuery.of(context);
    final box = context.findRenderObject() as RenderBox?;
    final triggerTop = box != null && box.hasSize
        ? box.localToGlobal(Offset.zero).dy
        : media.size.height / 2;
    var anchorTop = triggerTop;
    context.visitAncestorElements((e) {
      if (e.widget is ReevComposer) {
        final ro = e.renderObject;
        if (ro is RenderBox && ro.hasSize) {
          anchorTop = ro.localToGlobal(Offset.zero).dy;
        }
        return false;
      }
      return true;
    });
    final lift = (triggerTop - anchorTop).clamp(0.0, double.infinity);
    final room = anchorTop - media.padding.top - ReevSpacing.s4;
    final maxHeight = room.clamp(
      ReevPill.hitHeight * 3,
      media.size.height * 0.6,
    );
    final drill = drillDown && blocks.where((s) => s.label != null).length > 1;
    final footerH = (footer == null ? 0.0 : ReevPill.hitHeight + ReevSpacing.s2) + 16;
    final searchH = searchHint == null ? 0.0 : ReevPill.hitHeight;
    final listCap = (maxHeight - footerH - searchH)
        .clamp(ReevPill.hitHeight * 2, double.infinity);
    final double listH;
    if (drill) {
      // One height for every level so the menu does not jump when drilling in.
      final deepest = blocks.map((s) => s.options.length).fold(0, (a, b) => a > b ? a : b);
      final want = (blocks.length > deepest + 1 ? blocks.length : deepest + 1) *
          ReevPill.hitHeight;
      listH = want.clamp(0.0, listCap);
    } else {
      final headers = blocks.where((s) => s.label != null).length;
      final estimate = all.length * ReevPill.hitHeight +
          headers * 32 +
          (blocks.length - 1) * ReevSpacing.s1;
      listH = estimate.clamp(0.0, listCap);
    }
    final menuHeight = listH + footerH + searchH;
    final trigger = Semantics(
        button: !fixed,
        label: '$semanticLabel: ${triggerLabel ?? current.label}',
        // The level folded into the model trigger is drawn only in the
        // non-collapsed form; expose it here so it is readable either way.
        value: triggerSuffix,
        excludeSemantics: true,
        child: ConstrainedBox(
          constraints: const BoxConstraints(minHeight: ReevPill.hitHeight, minWidth: ReevPill.hitHeight),
          child: Padding(
            padding: compact
                ? EdgeInsets.zero
                : const EdgeInsetsDirectional.symmetric(horizontal: ReevSpacing.s2),
            child: compact
                ? Center(
                    widthFactor: 1,
                    heightFactor: 1,
                    child: compactIcon ??
                        LucideBrainIcon(
                            size: 16, color: colors.foregroundSubtle),
                  )
                : collapsed
                ? Row(mainAxisSize: MainAxisSize.min, children: [
                    CustomPaint(
                        size: const Size.square(16),
                        painter: _CubePainter(collapsedColor ?? colors.foregroundSubtle)),
                    const SizedBox(width: 6),
                    Container(
                      width: 2.8,
                      height: 14.1,
                      decoration: BoxDecoration(
                        color: const Color(0xFF4ABB71),
                        borderRadius: BorderRadius.circular(1.4),
                      ),
                    ),
                  ])
                : Row(mainAxisSize: MainAxisSize.min, children: [
              // One Text.rich (label + dimmer suffix): a long label ellipsizes
              // first and the suffix stays attached, instead of two flex
              // siblings splitting the width and both collapsing.
              Flexible(
                child: Text.rich(
                  TextSpan(
                    text: triggerLabel ?? current.label,
                    style: labelStyle ??
                        type.base.copyWith(
                            color: colors.foregroundSubtle,
                            fontWeight: FontWeight.w500),
                    children: [
                      if (triggerSuffix != null) ...[
                        const WidgetSpan(child: SizedBox(width: 5)),
                        TextSpan(
                          text: triggerSuffix,
                          style: suffixStyle ?? labelStyle,
                        ),
                      ],
                    ],
                  ),
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                ),
              ),
              if (!fixed)
                Icon(Icons.expand_more, size: chevronSize, color: colors.foregroundSubtle),
            ]),
          ),
        ),
      );
    if (fixed) return trigger;
    return PopupMenuButton<T>(
      key: menuKey,
      offset: Offset(0, -(lift + menuHeight + ReevSpacing.s2)),
      tooltip: semanticLabel,
      onOpened: onOpened,
      onSelected: onSelected,
      color: const Color(0x00000000),
      elevation: 0,
      padding: EdgeInsets.zero,
      constraints: BoxConstraints(
        minWidth: _menuWidth,
        maxWidth: _menuWidth,
        maxHeight: maxHeight + 16,
      ),
      itemBuilder: (_) => [
        _PillEntry<T>(
          sections: blocks,
          selected: selected,
          drill: drill,
          footer: footer,
          listHeight: listH,
          footerHeight: footerH,
          searchHeight: searchH,
          searchHint: searchHint,
          searchEmptyText: searchEmptyText,
          searchClearLabel: searchClearLabel,
        ),
      ],
      child: trigger,
    );
  }
}

class _PillEntry<T> extends PopupMenuEntry<T> {
  const _PillEntry({
    required this.sections,
    required this.selected,
    required this.drill,
    required this.footer,
    required this.listHeight,
    required this.footerHeight,
    this.searchHeight = 0,
    this.searchHint,
    this.searchEmptyText,
    this.searchClearLabel,
  });
  final List<ReevOptionSection<T>> sections;
  final T selected;
  final bool drill;
  final ReevOption<T>? footer;
  final double listHeight, footerHeight, searchHeight;
  final String? searchHint, searchEmptyText, searchClearLabel;
  @override
  double get height => listHeight + footerHeight + searchHeight;
  @override
  bool represents(T? value) => false;
  @override
  State<_PillEntry<T>> createState() => _PillEntryState<T>();
}

class _PillEntryState<T> extends State<_PillEntry<T>> {
  /// Index of the open provider, null at the provider list.
  int? _open;

  /// Row 17: the search field's text. A query replaces the drill levels with a
  /// flat list of matches, which is what the reference's searchbox does.
  final _search = TextEditingController();
  String _query = '';

  @override
  void dispose() {
    _search.dispose();
    super.dispose();
  }

  /// Every option with the group it belongs to, for searching across levels.
  List<({String? group, ReevOption<T> option})> get _flat => [
        for (final s in widget.sections)
          for (final o in s.options) (group: s.label, option: o),
      ];

  bool _holdsSelected(ReevOptionSection<T> s) =>
      s.options.any((o) => o.value == widget.selected);

  Widget _plain({
    Key? key,
    required String title,
    String? subtitle,
    Widget? leading,
    Widget? trailing,
    bool selected = false,
    required VoidCallback onTap,
  }) {
    final colors = context.colors;
    final row = InkWell(
      key: key,
      onTap: onTap,
      borderRadius: BorderRadius.circular(10),
      child: Container(
        constraints: const BoxConstraints(minHeight: ReevPill.hitHeight),
        padding: const EdgeInsetsDirectional.symmetric(
            horizontal: ReevSpacing.s2, vertical: 6),
        decoration: BoxDecoration(
          color: selected ? colors.foreground.withValues(alpha: 0.10) : null,
          borderRadius: BorderRadius.circular(10),
        ),
        child: Row(children: [
          if (leading != null) ...[
            IconTheme(
                data: IconThemeData(size: 20, color: colors.foregroundSubtle),
                child: leading),
            const SizedBox(width: ReevSpacing.s2),
          ],
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              mainAxisSize: MainAxisSize.min,
              children: [
                Text(title,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: context.typography.base.copyWith(
                        color: colors.foreground,
                        fontWeight:
                            selected ? FontWeight.w600 : FontWeight.w500)),
                if (subtitle != null)
                  Text(subtitle,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: context.typography.base.copyWith(
                          fontSize: 12, color: colors.foregroundSubtle)),
              ],
            ),
          ),
          if (trailing != null) ...[
            const SizedBox(width: ReevSpacing.s2),
            IconTheme(
                data: IconThemeData(size: 20, color: colors.foregroundSubtle),
                child: trailing),
          ],
        ]),
      ),
    );
    // The selection is drawn - tint, weight, check - and drawn is not said:
    // without this a screen reader reads the provider or model name and never
    // that it is the current one.
    return MergeSemantics(
      child: Semantics(selected: selected ? true : null, child: row),
    );
  }

  Widget _row(ReevOption<T> o) {
    final sel = o.value == widget.selected;
    return _plain(
      title: o.label,
      subtitle: o.subtitle,
      selected: sel,
      trailing: sel ? const Icon(Icons.check) : null,
      onTap: () => Navigator.pop<T>(context, o.value),
    );
  }

  Widget _section(ReevOptionSection<T> s) => Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (s.label != null)
            Padding(
              padding: const EdgeInsetsDirectional.fromSTEB(
                  ReevSpacing.s2, 8, ReevSpacing.s2, 2),
              child: Text(s.label!,
                  style: context.typography.base.copyWith(
                      fontSize: 12, color: context.colors.foregroundSubtle)),
            ),
          for (final o in s.options) _row(o),
        ],
      );

  Widget _back(ReevOptionSection<T> s) {
    final colors = context.colors;
    return Semantics(
      button: true,
      label: s.label,
      child: InkWell(
        key: const ValueKey('composer.menu.back'),
        onTap: () => setState(() => _open = null),
        child: Container(
          constraints: const BoxConstraints(minHeight: ReevPill.hitHeight),
          padding: const EdgeInsetsDirectional.symmetric(horizontal: ReevSpacing.s2),
          decoration: BoxDecoration(
            border: Border(bottom: BorderSide(color: colors.border)),
            
          ),
          child: Row(children: [
            // chevron_left mirrors itself in RTL (IconData.matchTextDirection),
            // so picking the glyph by hand flipped it twice and 'back' pointed
            // the wrong way in Arabic.
            Icon(Icons.chevron_left, size: 22, color: colors.foreground),
            const SizedBox(width: ReevSpacing.s1),
            Expanded(
              child: Text(
                s.label ?? '',
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: context.typography.base.copyWith(
                    color: colors.foreground, fontWeight: FontWeight.w600),
              ),
            ),
          ]),
        ),
      ),
    );
  }

  Widget _searchRow() {
    final colors = context.colors;
    final style = context.typography.base.copyWith(
      fontSize: 13,
      color: colors.foreground,
    );
    return SizedBox(
      height: widget.searchHeight,
      child: Row(
        children: [
          const SizedBox(width: 6),
          Icon(Icons.search, size: 16, color: colors.foregroundSubtle),
          const SizedBox(width: 6),
          Expanded(
            child: TextField(
              key: const ValueKey('composer.menu.search'),
              controller: _search,
              style: style,
              decoration: InputDecoration(
                isDense: true,
                border: InputBorder.none,
                hintText: widget.searchHint,
                hintStyle: style.copyWith(color: colors.foregroundSubtle),
              ),
              onChanged: (v) => setState(() => _query = v),
            ),
          ),
          if (_query.isNotEmpty)
            IconButton(
              key: const ValueKey('composer.menu.search.clear'),
              tooltip: widget.searchClearLabel,
              visualDensity: VisualDensity.compact,
              icon: Icon(Icons.close, size: 16, color: colors.foregroundSubtle),
              onPressed: () {
                _search.clear();
                setState(() => _query = '');
              },
            ),
        ],
      ),
    );
  }

  /// The search results: a flat list of matching rows (model name or provider
  /// name), or the catalog's empty line when nothing matches.
  Widget _searchResults() {
    final q = _query.trim().toLowerCase();
    final multi = widget.sections.where((s) => s.label != null).length > 1;
    final hits = [
      for (final e in _flat)
        if (e.option.label.toLowerCase().contains(q) ||
            (e.group?.toLowerCase().contains(q) ?? false))
          e,
    ];
    if (hits.isEmpty) {
      return Padding(
        key: const ValueKey('composer.menu.search.empty'),
        padding: const EdgeInsetsDirectional.symmetric(
          horizontal: ReevSpacing.s2,
          vertical: 12,
        ),
        child: Text(
          widget.searchEmptyText ?? '',
          style: context.typography.base.copyWith(
            fontSize: 13,
            color: context.colors.foregroundSubtle,
          ),
        ),
      );
    }
    return SingleChildScrollView(
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          for (final e in hits)
            _plain(
              title: e.option.label,
              subtitle: multi ? e.group : null,
              selected: e.option.value == widget.selected,
              trailing: e.option.value == widget.selected
                  ? const Icon(Icons.check)
                  : null,
              onTap: () => Navigator.pop<T>(context, e.option.value),
            ),
        ],
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final Widget list;
    if (widget.searchHint != null && _query.trim().isNotEmpty) {
      list = SizedBox(height: widget.listHeight, child: _searchResults());
    } else if (!widget.drill) {
      list = ConstrainedBox(
        constraints: BoxConstraints(maxHeight: widget.listHeight),
        child: SingleChildScrollView(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              for (final (i, s) in widget.sections.indexed) ...[
                if (i > 0) const SizedBox(height: ReevSpacing.s1),
                _section(s),
              ],
            ],
          ),
        ),
      );
    } else if (_open == null) {
      list = SizedBox(
        height: widget.listHeight,
        child: SingleChildScrollView(
          child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                for (final (i, s) in widget.sections.indexed)
                  _plain(
                    title: s.label ?? '',
                    selected: _holdsSelected(s),
                    // The provider holding the current model is marked, not
                    // only tinted: a model row is checked in the level below,
                    // and the reference marks the provider the same way. The
                    // chevron stays - it is the drill-down affordance.
                    trailing: Row(
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          if (_holdsSelected(s)) const Icon(Icons.check),
                          // Mirrors itself in RTL; a hand-picked glyph
                          // double-flipped and pointed outward in Arabic.
                          const Icon(Icons.chevron_right),
                        ]),
                    onTap: () => setState(() => _open = i),
                  ),
              ]),
        ),
      );
    } else {
      final s = widget.sections[_open!];
      list = SizedBox(
        height: widget.listHeight,
        child: SingleChildScrollView(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              _back(s),
              for (final o in s.options) _row(o),
            ],
          ),
        ),
      );
    }
    final f = widget.footer;
    final colors = context.colors;
    return Container(
      decoration: BoxDecoration(
        color: colors.panel,
        borderRadius: BorderRadius.circular(14),
        border: Border.all(color: colors.border),
      ),
      clipBehavior: Clip.antiAlias,
      padding: const EdgeInsets.all(4),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (widget.searchHint != null) _searchRow(),
          list,
          if (f != null) ...[
            Divider(height: ReevSpacing.s2, thickness: 1, color: colors.border),
            _plain(
              key: const ValueKey('composer.menu.footer'),
              title: f.label,
              leading: const Icon(Icons.tune),
              onTap: () => Navigator.pop<T>(context, f.value),
            ),
          ],
        ],
      ),
    );
  }
}


/// Solid outlined cube (video model glyph): hexagon outline plus the three
/// inner edges. Replaces the Material view_in_ar glyph, whose dashed corner
/// brackets read as a scan icon.
class _CubePainter extends CustomPainter {
  _CubePainter(this.color);
  final Color color;
  @override
  void paint(Canvas canvas, Size size) {
    canvas.scale(size.width / 24);
    final p = Paint()
      ..color = color
      ..style = PaintingStyle.stroke
      ..strokeWidth = 1.8
      ..strokeJoin = StrokeJoin.round
      ..strokeCap = StrokeCap.round;
    final hex = Path()
      ..moveTo(12, 2.5)
      ..lineTo(20.5, 7.25)
      ..lineTo(20.5, 16.75)
      ..lineTo(12, 21.5)
      ..lineTo(3.5, 16.75)
      ..lineTo(3.5, 7.25)
      ..close();
    canvas.drawPath(hex, p);
    canvas.drawPath(
        Path()
          ..moveTo(3.5, 7.25)
          ..lineTo(12, 12)
          ..lineTo(20.5, 7.25)
          ..moveTo(12, 12)
          ..lineTo(12, 21.5),
        p);
  }

  @override
  bool shouldRepaint(_CubePainter o) => o.color != color;
}

/// Natural width of a pill trigger showing [label], without laying the pill
/// out: the horizontal padding, the text at the pill's own style, and the
/// chevron. A caller that has to decide whether a row still has room for the
/// word measures with this instead of guessing at a threshold.
double pillTriggerWidth(BuildContext context, String label,
    {double chevronSize = 18, TextStyle? labelStyle}) {
  final style = labelStyle ??
      context.typography.base.copyWith(fontWeight: FontWeight.w500);
  final tp = TextPainter(
    text: TextSpan(text: label, style: style),
    maxLines: 1,
    textDirection: Directionality.of(context),
  )..layout();
  return ReevSpacing.s2 * 2 + tp.width + chevronSize;
}
