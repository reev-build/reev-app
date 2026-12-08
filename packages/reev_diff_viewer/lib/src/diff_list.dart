import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'diff_model.dart';
import 'diff_style.dart';
import 'word_diff.dart';

sealed class DiffItem {
  const DiffItem();
}

/// Long-press on a rendered code row: the row, its 1-based index in [items]
/// and the global press position (for menus).
typedef ReevDiffRowLongPress = void Function(
  BuildContext context,
  DiffRowItem item,
  Offset globalPosition,
);

class DiffRowItem extends DiffItem {
  const DiffRowItem({
    required this.kind,
    required this.content,
    this.number,
    this.words,
  });
  final DiffLineKind kind;
  final String content;
  final int? number;
  final List<WordSpan>? words;
}

/// Hunk separator ("N unmodified lines"); [onTap] makes it expandable.
class DiffSeparatorItem extends DiffItem {
  const DiffSeparatorItem(this.label, {this.onTap});
  final String label;
  final VoidCallback? onTap;
}

/// Thin spacer used by the "simple" hunk separator style.
class DiffSimpleSeparatorItem extends DiffItem {
  const DiffSimpleSeparatorItem();
}

/// Plain message row (the "N lines omitted" marker).
class DiffNoteItem extends DiffItem {
  const DiffNoteItem(this.label);
  final String label;
}

/// Shared scroller for both diff renderers. Code is always laid out LTR with
/// the gutter on the physical left (the original uses `sticky left-0`);
/// labels keep the ambient direction.
class DiffListView extends StatefulWidget {
  const DiffListView({
    super.key,
    required this.items,
    required this.fontSize,
    this.showLineNumbers = true,
    this.wrapLongLines = false,
    this.shrinkWrap = false,
    this.style = ReevDiffStyle.original,
    this.spanBuilder,
    this.background,
    this.onRowLongPress,
    this.lineA11y,
  });
  final List<DiffItem> items;
  final double fontSize;
  final bool showLineNumbers;
  final bool wrapLongLines;
  final bool shrinkWrap;
  final ReevDiffStyle style;
  final ReevDiffSpanBuilder? spanBuilder;
  final Color? background;
  final ReevDiffRowLongPress? onRowLongPress;
  final String Function(DiffLineKind kind, String content)? lineA11y;

  @override
  State<DiffListView> createState() => _DiffListViewState();
}

class _DiffListViewState extends State<DiffListView> {
  final _h = ScrollController();

  /// Rows past which a shrink-wrapped diff stops hugging its content and gets
  /// a bounded, lazy viewport instead. A shrink-wrapped list under an
  /// unbounded height has to lay out every row to size itself, so a 10k-line
  /// patch built 10k rows before the first frame.
  static const int lazyRowThreshold = 80;

  /// Height given to the lazy viewport: the smaller of the height the parent
  /// offers and 60% of the screen.
  ///
  /// The 60% is a design choice, not a measurement: it keeps a long diff from
  /// swallowing the sheet it sits in. Changing it is this one line, and
  /// [_lazyHeight] is the only place that decides the bound.
  double _lazyHeight(BuildContext ctx, BoxConstraints c) {
    final screen = MediaQuery.maybeOf(ctx)?.size.height ?? 800;
    final cap = screen * 0.6;
    return c.maxHeight.isFinite ? math.min(c.maxHeight, cap) : cap;
  }

  @override
  void dispose() {
    _h.dispose();
    super.dispose();
  }

  double _charWidth(TextStyle s) {
    final tp = TextPainter(
      text: TextSpan(text: 'M' * 20, style: s),
      textDirection: TextDirection.ltr,
    )..layout();
    return tp.width / 20;
  }

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final labelDir = Directionality.of(context);
    final bg = widget.background ?? colors.background;
    final base = reevDiffTextStyle(context, widget.fontSize);
    final st = widget.style;
    final lineH = widget.fontSize * 1.625;
    final cw = _charWidth(base);
    var maxLen = 0;
    for (final it in widget.items) {
      if (it is DiffRowItem) maxLen = math.max(maxLen, it.content.length);
    }
    final gutter = widget.showLineNumbers ? st.gutterWidth : 0.0;
    final contentW = gutter + st.codePadding * 2 + maxLen * cw;

    Widget row(BuildContext ctx, int i, double rowWidth) {
      final it = widget.items[i];
      Widget w;
      switch (it) {
        case DiffRowItem():
          w = _CodeRow(
            item: it,
            index: i,
            base: base,
            style: st,
            bg: bg,
            showNumber: widget.showLineNumbers,
            wrap: widget.wrapLongLines,
            hc: widget.wrapLongLines ? null : _h,
            spanBuilder: widget.spanBuilder,
            lineA11y: widget.lineA11y,
          );
          final lp = widget.onRowLongPress;
          if (lp != null) {
            w = GestureDetector(
              behavior: HitTestBehavior.opaque,
              onLongPressStart: (d) => lp(ctx, it, d.globalPosition),
              child: w,
            );
          }
        case DiffSeparatorItem():
          w = _Separator(item: it, base: base, style: st, dir: labelDir);
        case DiffSimpleSeparatorItem():
          w = Container(height: 8, color: colors.surface);
        case DiffNoteItem():
          w = Padding(
            padding: const EdgeInsets.symmetric(horizontal: 12),
            child: Directionality(
              textDirection: labelDir,
              child: Align(
                alignment: AlignmentDirectional.centerStart,
                child: Text(
                  it.label,
                  style: base.copyWith(color: colors.foregroundSubtle),
                ),
              ),
            ),
          );
      }
      if (!widget.wrapLongLines && it is! DiffNoteItem) {
        return SizedBox(width: rowWidth, child: w);
      }
      return w;
    }

    return Directionality(
      textDirection: TextDirection.ltr,
      child: ColoredBox(
        color: bg,
        child: LayoutBuilder(builder: (ctx, c) {
          final viewport = c.maxWidth.isFinite ? c.maxWidth : contentW;
          final w = math.max(viewport, contentW);
          final list = ListView.builder(
            shrinkWrap: widget.shrinkWrap,
            itemCount: widget.items.length,
            itemBuilder: (ctx, i) => row(ctx, i, w),
          );
          final lazy =
              widget.shrinkWrap && widget.items.length > lazyRowThreshold;
          if (widget.wrapLongLines) {
            if (!lazy) return list;
            return SizedBox(
              height: _lazyHeight(ctx, c),
              child: ListView.builder(
                itemCount: widget.items.length,
                itemBuilder: (ctx, i) => row(ctx, i, w),
              ),
            );
          }
          if (lazy) {
            return SingleChildScrollView(
              controller: _h,
              scrollDirection: Axis.horizontal,
              child: SizedBox(
                width: w,
                height: _lazyHeight(ctx, c),
                child: ListView.builder(
                  itemCount: widget.items.length,
                  itemBuilder: (ctx, i) => row(ctx, i, w),
                ),
              ),
            );
          }
          return SingleChildScrollView(
            controller: _h,
            scrollDirection: Axis.horizontal,
            child: SizedBox(
              width: w,
              height: widget.shrinkWrap ? null : c.maxHeight,
              child: widget.shrinkWrap
                  ? ListView.builder(
                      shrinkWrap: true,
                      physics: const NeverScrollableScrollPhysics(),
                      itemCount: widget.items.length,
                      itemBuilder: (ctx, i) => row(ctx, i, w),
                    )
                  : ListView.builder(
                      itemExtent: lineH,
                      itemCount: widget.items.length,
                      itemBuilder: (ctx, i) => row(ctx, i, w),
                    ),
            ),
          );
        }),
      ),
    );
  }
}

class _CodeRow extends StatelessWidget {
  const _CodeRow({
    required this.item,
    required this.index,
    required this.base,
    required this.style,
    required this.bg,
    required this.showNumber,
    required this.wrap,
    required this.hc,
    required this.spanBuilder,
    required this.lineA11y,
  });
  final DiffRowItem item;
  final int index;
  final TextStyle base;
  final ReevDiffStyle style;
  final Color bg;
  final bool showNumber;
  final bool wrap;
  final ScrollController? hc;
  final ReevDiffSpanBuilder? spanBuilder;
  final String Function(DiffLineKind kind, String content)? lineA11y;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final diff = switch (item.kind) {
      DiffLineKind.added => colors.diffAdded,
      DiffLineKind.removed => colors.diffRemoved,
      DiffLineKind.context => null,
    };
    final rowBg = diff == null ? null : style.rowColor(diff);
    final gutterBg = diff == null ? bg : style.gutterColor(diff, bg);
    final numColor = diff ?? colors.foregroundSubtlest;

    Widget gutter = const SizedBox.shrink();
    if (showNumber) {
      gutter = Container(
        width: style.gutterWidth,
        decoration: BoxDecoration(
          color: gutterBg,
          border: Border(right: BorderSide(color: colors.border)),
        ),
        padding: const EdgeInsets.symmetric(horizontal: 8),
        alignment: Alignment.topRight,
        child: Text(
          item.number?.toString() ?? '',
          style: base.copyWith(
            color: numColor,
            fontFeatures: const [FontFeature.tabularFigures()],
          ),
          textAlign: TextAlign.right,
        ),
      );
      if (hc != null) {
        gutter = AnimatedBuilder(
          animation: hc!,
          builder: (_, child) => Transform.translate(
            offset: Offset(hc!.hasClients ? hc!.offset : 0, 0),
            child: child,
          ),
          child: gutter,
        );
      }
    }

    final spans = _spans(context, diff);
    final text = Padding(
      padding: EdgeInsets.symmetric(horizontal: style.codePadding),
      child: Text.rich(
        TextSpan(style: base, children: spans),
        softWrap: wrap,
        overflow: TextOverflow.clip,
      ),
    );

    Widget content = Row(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        if (showNumber) gutter,
        Expanded(child: text),
      ],
    );
    if (wrap && showNumber) {
      // gutter must stretch to the wrapped height
      content = IntrinsicHeight(
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [gutter, Expanded(child: text)],
        ),
      );
    }
    final a11y = lineA11y;
    return Semantics(
      label: a11y == null ? item.content : a11y(item.kind, item.content),
      excludeSemantics: true,
      child: Stack(
      children: [
        Positioned.fill(child: ColoredBox(color: rowBg ?? const Color(0x00000000))),
        content,
        if (diff != null)
          Positioned(
            left: 0,
            top: 0,
            bottom: 0,
            width: style.barWidth,
            child: ColoredBox(color: diff),
          ),
      ],
      ),
    );
  }

  List<InlineSpan> _spans(BuildContext context, Color? diff) {
    final content = item.content.isEmpty ? ' ' : item.content;
    final words = item.words;
    final changed = diff != null && words != null && words.any((w) => w.changed);
    final custom = spanBuilder?.call(content, index, base);
    if (!changed) return custom ?? [TextSpan(text: content)];

    // A changed row marks its changed runs with a tint. The text colour still
    // belongs to the syntax spans (or to the row, when there is no builder):
    // before this, the word diff took the colour as well, so a themed line lost
    // its palette on exactly the rows a reader looks at.
    final syntax = custom ?? [TextSpan(text: content)];
    final total = syntax.fold<int>(
      0,
      (n, s) => n + (s is TextSpan ? (s.text?.length ?? 0) : 0),
    );
    if (total != content.length) {
      // RTL isolation inserts directional marks, so the syntax spans no longer
      // line up with the word ranges. Keep the old tint-only rendering rather
      // than paint the emphasis in the wrong place.
      return [
        for (final w in words)
          TextSpan(
            text: content.substring(
                math.min(w.start, content.length), math.min(w.end, content.length)),
            style: w.changed
                ? TextStyle(backgroundColor: style.wordColor(diff))
                : null,
          ),
      ];
    }

    final runs = [
      for (final w in words)
        if (w.changed)
          (math.max(0, w.start), math.min(content.length, w.end)),
    ];
    bool inRun(int i) => runs.any((r) => i >= r.$1 && i < r.$2);
    final out = <InlineSpan>[];
    var offset = 0;
    for (final span in syntax) {
      final text = span is TextSpan ? span.text : null;
      if (text == null || text.isEmpty) {
        out.add(span);
        continue;
      }
      var start = 0;
      for (var i = 1; i <= text.length; i++) {
        if (i < text.length && inRun(offset + i) == inRun(offset + start)) {
          continue;
        }
        final piece = text.substring(start, i);
        out.add(
          TextSpan(
            text: piece,
            style: inRun(offset + start)
                ? (span.style ?? const TextStyle())
                    .copyWith(backgroundColor: style.wordColor(diff))
                : span.style,
          ),
        );
        start = i;
      }
      offset += text.length;
    }
    return out;
  }
}

class _Separator extends StatelessWidget {
  const _Separator({required this.item, required this.base, required this.style, required this.dir});
  final TextDirection dir;
  final DiffSeparatorItem item;
  final TextStyle base;
  final ReevDiffStyle style;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final label = Directionality(
      textDirection: dir,
      child: Text(
        item.label,
        style: base.copyWith(color: colors.foregroundSubtle, fontSize: base.fontSize! - 1),
      ),
    );
    return Material(
      color: colors.surface,
      child: InkWell(
        onTap: item.onTap,
        child: Container(
          padding: EdgeInsets.only(left: style.separatorInset),
          alignment: Alignment.centerLeft,
          child: label,
        ),
      ),
    );
  }
}
