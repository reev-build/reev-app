import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/gestures.dart';
import 'package:flutter/rendering.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart' show ReevPageSlideRoute;
import 'package:flutter/services.dart';
import 'package:flutter_math_fork/flutter_math.dart';
import 'package:markdown/markdown.dart' as md;

import 'bidi.dart';
import 'blocks.dart';
import 'engine.dart';
import 'file_link.dart';
import 'citation.dart';
import 'citation_card.dart';
import 'code_lang_icon.dart';
import 'artifact_images.dart';
import 'highlight_util.dart';
import 'mermaid.dart';
import 'theme.dart';

final _diagramKeyword = RegExp(
  r'^\s*(flowchart|graph|sequenceDiagram|classDiagram|stateDiagram(-v2)?|erDiagram|journey|gantt|pie|quadrantChart|requirementDiagram|gitGraph|mindmap|timeline|sankey-beta|xychart-beta|block-beta|packet-beta|architecture-beta|C4\w*)\b',
);

/// Dominant language direction: more RTL letters than Latin letters => RTL,
/// more Latin => LTR, tie => first strong character. Null: no letters.
TextDirection? dominantDirection(String text) {
  var rtl = 0, latin = 0;
  for (final c in text.runes) {
    if ((c >= 0x0590 && c <= 0x08FF) ||
        (c >= 0xFB1D && c <= 0xFDFF) ||
        (c >= 0xFE70 && c <= 0xFEFF)) {
      rtl++;
    } else if ((c >= 0x41 && c <= 0x5A) || (c >= 0x61 && c <= 0x7A)) {
      latin++;
    }
  }
  if (rtl == 0 && latin == 0) return firstStrongOrNull(text);
  if (rtl == latin) return firstStrongOrNull(text);
  return rtl > latin ? TextDirection.rtl : TextDirection.ltr;
}

bool isMermaidFence(String lang, String code) {
  final l = lang.toLowerCase();
  if (l == 'mermaid' || l == 'mmd') return true;
  if (l.isEmpty || l == 'text' || l == 'plain')
    return _diagramKeyword.hasMatch(code);
  return false;
}

/// Streaming-aware markdown view. Pass the FULL text each time; the engine
/// reuses closed blocks. `streaming` true only for a live stream; completed
/// and history messages are static (full parse once, no repair).
/// Style of an `<h1>`..`<h6>` inside a reply.
///
/// Reference `messageMarkdownHeadingClassNames`
/// (packages/ui/src/components/ai-elements/message.tsx:461-468 @82a618d4):
/// h1 is body+4px, h2 body+2px, h3-h6 are body size; all semibold except h5
/// (medium) and h6 (normal). The scale this replaces (1.6/1.4/1.25/1.1/1.0/0.95
/// at w700) let an h1 stand at 24px bold and dominate a reply.
TextStyle markdownHeadingStyle(MdTheme t, int level) {
  const bump = [4.0, 2.0, 0.0, 0.0, 0.0, 0.0];
  const weight = [
    FontWeight.w600,
    FontWeight.w600,
    FontWeight.w600,
    FontWeight.w600,
    FontWeight.w500,
    FontWeight.w400,
  ];
  final i = (level - 1).clamp(0, 5);
  return t.body.copyWith(
    fontSize: t.fontSize + bump[i],
    fontWeight: weight[i],
  );
}

class MarkdownView extends StatefulWidget {
  const MarkdownView({
    super.key,
    required this.text,
    this.streaming = false,
    this.context = const MdContext(),
    this.theme,
    this.selectable = false,
  });
  final String text;
  final bool streaming;
  final MdContext context;
  final MdTheme? theme;

  /// Wrap in SelectionArea. Off by default: place one SelectionArea around
  /// the whole message column instead.
  final bool selectable;

  @override
  State<MarkdownView> createState() => _MarkdownViewState();
}

/// Shared engine + per-block widget cache for [MarkdownView] and
/// [MarkdownSliver].
mixin _MdBlocksState<W extends StatefulWidget> on State<W> {
  String get mdText;
  bool get mdStreaming;
  MdContext get mdCtx;
  MdTheme? get mdTheme;

  MdEngine _mkEngine() => MdEngine(
    hideCitations: mdCtx.renderCitations,
    workspacePath: mdCtx.workspacePath,
    homePath: mdCtx.homePath,
  );

  late MdEngine _engine;
  List<MdBlock> _blocks = const [];
  Object? _fatal;

  @override
  void initState() {
    super.initState();
    _engine = _mkEngine();
    _run();
  }

  void mdUpdate(String oldText, bool oldStreaming, MdContext o) {
    final n = mdCtx;
    if (o.renderCitations != n.renderCitations ||
        o.workspacePath != n.workspacePath ||
        o.homePath != n.homePath) {
      _engine = _mkEngine();
      _run();
      return;
    }
    if (oldText != mdText || oldStreaming != mdStreaming) _run();
  }

  void _run() {
    try {
      _blocks = _engine.update(mdText, streaming: mdStreaming);
      _fatal = null;
    } catch (e) {
      _fatal = e; // message-level fallback: raw text
    }
  }

  // Widget cache: a closed block whose MdBlock instance the engine reused
  // maps to the *same* Widget instance, so Flutter skips its subtree on every
  // streaming chunk (identical widgets are not rebuilt). Invalidated when
  // theme, context, or streaming mode change.
  _BlockBuilder? _builder;
  ThemeData? _sigThemeData;
  MdTheme? _sigTheme;
  MdTheme? _derivedTheme;
  MdContext? _sigCtx;
  bool? _sigStreaming;
  TextDirection? _sigDir;
  int builtWidgets = 0; // test/perf counter

  @override
  void dispose() {
    _builder?.dispose();
    super.dispose();
  }

  MdTheme _theme(BuildContext context) {
    if (mdTheme != null) return mdTheme!;
    final td = Theme.of(context);
    if (_derivedTheme == null || !identical(_sigThemeData, td)) {
      _sigThemeData = td;
      _derivedTheme = MdTheme.fromTheme(td);
    }
    return _derivedTheme!;
  }

  _BlockBuilder _builderFor(MdTheme theme, TextDirection appDir) {
    if (_builder == null ||
        !identical(_sigTheme, theme) ||
        !identical(_sigCtx, mdCtx) ||
        _sigStreaming != mdStreaming ||
        _sigDir != appDir) {
      _builder?.dispose();
      _builder = _BlockBuilder(theme, mdCtx, mdStreaming, appDir);
      _sigDir = appDir;
      _sigTheme = theme;
      _sigCtx = mdCtx;
      _sigStreaming = mdStreaming;
      // fresh Expando: nothing cached survives a signature change
      _builtReset();
    }
    return _builder!;
  }

  Expando<Widget> _cache = Expando<Widget>();
  void _builtReset() => _cache = Expando<Widget>();

  Widget _blockWidget(_BlockBuilder b, MdBlock blk) {
    if (!blk.open) {
      final hit = _cache[blk];
      if (hit != null) return hit;
    }
    builtWidgets++;
    final w = KeyedSubtree(
      key: ValueKey('${blk.id}:${blk.hash}:${blk.open}'),
      child: b.safeBlock(blk),
    );
    if (!blk.open) _cache[blk] = w;
    return w;
  }
}

class _MarkdownViewState extends State<MarkdownView> with _MdBlocksState {
  @override
  String get mdText => widget.text;
  @override
  bool get mdStreaming => widget.streaming;
  @override
  MdContext get mdCtx => widget.context;
  @override
  MdTheme? get mdTheme => widget.theme;

  @override
  void didUpdateWidget(MarkdownView old) {
    super.didUpdateWidget(old);
    mdUpdate(old.text, old.streaming, old.context);
  }

  @override
  Widget build(BuildContext context) {
    final theme = _theme(context);
    Widget child;
    if (_fatal != null) {
      child = SelectableText(widget.text, style: theme.body);
    } else {
      final b = _builderFor(theme, Directionality.of(context));
      child = Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        mainAxisSize: MainAxisSize.min,
        children: [for (final blk in _blocks) _blockWidget(b, blk)],
      );
    }
    return widget.selectable ? SelectionArea(child: child) : child;
  }
}

/// Lazy variant for long messages: blocks are built (and laid out) only when
/// scrolled near the viewport, so a 30k-char history message does not cost
/// its full build up front. Use inside a CustomScrollView. Same engine,
/// caching and rendering as [MarkdownView]; selection is the caller's
/// (wrap the scroll view in one SelectionArea).
class MarkdownSliver extends StatefulWidget {
  const MarkdownSliver({
    super.key,
    required this.text,
    this.streaming = false,
    this.context = const MdContext(),
    this.theme,
    this.cacheExtent,
  });
  final String text;
  final bool streaming;
  final MdContext context;
  final MdTheme? theme;
  final double? cacheExtent;
  @override
  State<MarkdownSliver> createState() => _MarkdownSliverState();
}

class _MarkdownSliverState extends State<MarkdownSliver> with _MdBlocksState {
  @override
  String get mdText => widget.text;
  @override
  bool get mdStreaming => widget.streaming;
  @override
  MdContext get mdCtx => widget.context;
  @override
  MdTheme? get mdTheme => widget.theme;

  @override
  void didUpdateWidget(MarkdownSliver old) {
    super.didUpdateWidget(old);
    mdUpdate(old.text, old.streaming, old.context);
  }

  @override
  Widget build(BuildContext context) {
    final theme = _theme(context);
    if (_fatal != null) {
      return SliverToBoxAdapter(
        child: SelectableText(widget.text, style: theme.body),
      );
    }
    final b = _builderFor(theme, Directionality.of(context));
    final blocks = _blocks;
    return SliverList(
      delegate: SliverChildBuilderDelegate(
        (c, i) => _blockWidget(b, blocks[i]),
        childCount: blocks.length,
        findChildIndexCallback: (k) {
          if (k is! ValueKey<String>) return null;
          for (var i = 0; i < blocks.length; i++) {
            final blk = blocks[i];
            if ('${blk.id}:${blk.hash}:${blk.open}' == k.value) return i;
          }
          return null;
        },
      ),
    );
  }
}

class _BlockBuilder {
  _BlockBuilder(this.t, this.c, this.streaming, this.appDir);
  final MdTheme t;
  final MdContext c;
  final bool streaming;
  final TextDirection appDir;

  /// Sticky direction (streaming rule): a block with no strong character yet
  /// ("1.", "-", emoji, digits) inherits the previous block's direction, else
  /// the app direction. A strong character sets it once.
  TextDirection? _last;
  TextDirection _resolve(TextDirection? strong) {
    if (strong != null) _last = strong;
    return strong ?? _last ?? appDir;
  }

  final _recognizers = <TapGestureRecognizer>[];

  void dispose() {
    for (final r in _recognizers) {
      r.dispose();
    }
    _recognizers.clear();
  }

  /// Per-block try/catch: a failing block degrades to raw text, not an
  /// error widget (equivalent of the web error boundary).
  Widget safeBlock(MdBlock blk) {
    try {
      return Padding(
        padding: const EdgeInsets.only(bottom: 10),
        child: _block(blk),
      );
    } catch (_) {
      return Padding(
        padding: const EdgeInsets.only(bottom: 10),
        child: Text(
          blk.raw.src,
          style: t.body,
          textDirection: firstStrongDirection(blk.raw.src),
        ),
      );
    }
  }

  Widget _block(MdBlock blk) {
    switch (blk.kind) {
      case BlockKind.fence:
        return CodeBlockView(
          code: blk.raw.src,
          lang: blk.raw.fenceLang,
          closed: blk.raw.closed,
          streaming: streaming,
          theme: t,
          ctx: c,
        );
      case BlockKind.math:
        return _mathBlock(blk);
      default:
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [for (final n in blk.nodes) _node(n, 0)],
        );
    }
  }

  Widget _mathBlock(MdBlock blk) {
    if (!blk.raw.closed || streaming && blk.open) {
      // never an error widget while streaming: raw text until closed
      return Directionality(
        textDirection: TextDirection.ltr,
        child: Text('\$\$${blk.raw.src}', style: t.mono),
      );
    }
    return Directionality(
      textDirection: TextDirection.ltr,
      child: SingleChildScrollView(
        scrollDirection: Axis.horizontal,
        child: MathTexCache.build(blk.raw.src, display: true, theme: t),
      ),
    );
  }

  // ---- block nodes ----
  Widget _node(md.Node n, int depth) {
    if (n is md.Text) {
      return _para([n], n.text);
    }
    final e = n as md.Element;
    switch (e.tag) {
      case 'p':
        return _para(e.children ?? const [], e.textContent);
      case 'h1':
      case 'h2':
      case 'h3':
      case 'h4':
      case 'h5':
      case 'h6':
        final level = int.parse(e.tag.substring(1));
        final st = markdownHeadingStyle(t, level);
        final hk = e.children ?? const <md.Node>[];
        final dir = _resolve(_strongOf(hk));
        return Padding(
          // The reference spaces every heading 24px above and 16px below
          // (mt-6 mb-4). Every block here already carries 10px below it
          // (safeBlock), so the heading contributes the remaining 14 above and
          // 6 below to land on the same 24/16 gaps.
          padding: const EdgeInsets.only(top: 14, bottom: 6),
          child: Directionality(
            textDirection: dir,
            child: _rich(
              _inline(
                hk,
                st,
                dir,
                iso: dir == TextDirection.rtl || _hasRtl(hk),
              ),
              st,
            ),
          ),
        );
      case 'blockquote':
        final dir = _resolve(_strongOf(e.children ?? const <md.Node>[]));
        return Directionality(
          textDirection: dir,
          child: Container(
            margin: const EdgeInsets.only(bottom: 2),
            padding: const EdgeInsetsDirectional.only(start: 12),
            decoration: BoxDecoration(
              border: BorderDirectional(
                start: BorderSide(color: t.quoteBar, width: 3),
              ),
            ),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                for (final ch in e.children ?? const <md.Node>[])
                  _node(ch, depth),
              ],
            ),
          ),
        );
      case 'ul':
      case 'ol':
        return _list(e, depth);
      case 'pre':
        final code = e.textContent;
        var lang = '';
        final inner = e.children?.isNotEmpty == true ? e.children!.first : null;
        if (inner is md.Element) {
          final cls = inner.attributes['class'] ?? '';
          if (cls.startsWith('language-')) lang = cls.substring(9);
        }
        return CodeBlockView(
          code: code.trimRight(),
          lang: lang,
          closed: true,
          streaming: streaming,
          theme: t,
          ctx: c,
        );
      case 'hr':
        return Divider(color: t.border, height: 20);
      case 'table':
        return _table(e);
      case 'img':
        return _image(e);
      default:
        return _para(e.children ?? [e], e.textContent);
    }
  }

  /// First-strong direction of inline/block nodes, skipping code, math,
  /// images and checkboxes (the original isolates them from the scan).
  TextDirection? _strongOf(Iterable<md.Node> nodes) {
    final b = StringBuffer();
    void walk(md.Node n) {
      if (n is md.Text) {
        b.write(n.text);
      } else if (n is md.Element) {
        if (const {
          'code',
          'math-inline',
          'img',
          'input',
          'pre',
        }.contains(n.tag)) {
          return;
        }
        for (final c in n.children ?? const <md.Node>[]) {
          walk(c);
        }
      }
    }

    nodes.forEach(walk);
    return firstStrongOrNull(b.toString());
  }

  bool _hasRtl(Iterable<md.Node> nodes) =>
      nodes.any((n) => containsRtl(n.textContent));

  /// Text.rich with a semantics label free of isolate characters.
  Widget _rich(List<InlineSpan> spans, TextStyle st, {TextAlign? align}) {
    final span = TextSpan(children: spans, style: st);
    var plain = '';
    var plainOk = true;
    span.visitChildren((x) {
      if (x is TextSpan) {
        if (x.recognizer != null) plainOk = false;
        plain += x.text ?? '';
      } else {
        plainOk = false;
      }
      return true;
    });
    final hasCtl = plain != stripBidiControls(plain);
    return Text.rich(
      span,
      textAlign: align ?? TextAlign.start,
      semanticsLabel: plainOk && hasCtl ? stripBidiControls(plain) : null,
    );
  }

  Widget _para(List<md.Node> kids, String plain) {
    // image-only paragraph(s) => gallery group
    final imgs = kids
        .whereType<md.Element>()
        .where((e) => e.tag == 'img')
        .toList();
    if (imgs.isNotEmpty &&
        kids.every(
          (k) =>
              k is md.Element && (k.tag == 'img' || k.tag == 'br') ||
              (k is md.Text && k.text.trim().isEmpty),
        )) {
      return Wrap(
        spacing: 8,
        runSpacing: 8,
        children: [for (final i in imgs) _image(i)],
      );
    }
    final dir = _resolve(_strongOf(kids));
    return Directionality(
      textDirection: dir,
      child: _rich(
        _inline(
          kids,
          t.body,
          dir,
          iso: dir == TextDirection.rtl || _hasRtl(kids),
        ),
        t.body,
      ),
    );
  }

  Widget _image(md.Element e) {
    final src = e.attributes['src'] ?? '';
    final alt = e.attributes['alt'] ?? '';
    if (c.imageBuilder != null) return c.imageBuilder!(src, alt);
    return MarkdownImageView(src: src, alt: alt, ctx: c, theme: t);
  }

  Widget _list(md.Element e, int depth) {
    final ordered = e.tag == 'ol';
    final start = int.tryParse(e.attributes['start'] ?? '') ?? 1;
    final items = (e.children ?? const [])
        .whereType<md.Element>()
        .where((x) => x.tag == 'li')
        .toList();
    // One direction per list, by dominant language: bullets and text stay on
    // one edge; each item's inline order is fixed by isolates.
    final texts = StringBuffer();
    for (final it in items) {
      final b = StringBuffer();
      void walk(md.Node n) {
        if (n is md.Text) {
          b.write(n.text);
        } else if (n is md.Element &&
            !const {
              'code',
              'math-inline',
              'img',
              'input',
              'pre',
              'ul',
              'ol',
            }.contains(n.tag)) {
          n.children?.forEach(walk);
        }
      }

      it.children?.forEach(walk);
      texts
        ..write(b)
        ..write(' ');
    }
    final all = texts.toString();
    final strong = dominantDirection(all);
    final dir = _resolve(strong);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        for (var i = 0; i < items.length; i++)
          _listItem(items[i], ordered, start + i, depth, dir),
      ],
    );
  }

  Widget _listItem(
    md.Element li,
    bool ordered,
    int number,
    int depth,
    TextDirection dir,
  ) {
    final kids = li.children ?? const <md.Node>[];
    // task list checkbox
    md.Element? checkbox;
    if (kids.isNotEmpty &&
        kids.first is md.Element &&
        (kids.first as md.Element).tag == 'input') {
      checkbox = kids.first as md.Element;
    } else if (kids.isNotEmpty && kids.first is md.Element) {
      final fk = (kids.first as md.Element).children;
      if (fk != null &&
          fk.isNotEmpty &&
          fk.first is md.Element &&
          (fk.first as md.Element).tag == 'input') {
        checkbox = fk.first as md.Element;
      }
    }
    final inline = <md.Node>[];
    final blocks = <md.Node>[];
    for (final k in kids) {
      if (k is md.Text ||
          (k is md.Element &&
              const {
                'em',
                'strong',
                'a',
                'code',
                'del',
                'br',
                'math-inline',
                'input',
              }.contains(k.tag))) {
        inline.add(k);
      } else {
        blocks.add(k);
      }
    }
    Widget marker;
    if (checkbox != null) {
      final checked = checkbox.attributes.containsKey('checked');
      marker = Icon(
        checked ? Icons.check_box : Icons.check_box_outline_blank,
        size: t.fontSize + 2,
        color: t.muted,
      );
    } else if (ordered) {
      marker = Text(
        '$number.',
        style: t.body.copyWith(color: t.muted),
        textDirection: TextDirection.ltr,
      );
    } else {
      // drawn, not a glyph: '•'/'◦' are missing from some fallback fonts (tofu)
      final d = t.fontSize * 0.32;
      marker = Padding(
        padding: EdgeInsets.only(top: t.fontSize * t.lineHeight / 2 - d / 2),
        child: Container(
          key: const ValueKey('bullet'),
          width: d,
          height: d,
          decoration: BoxDecoration(
            shape: BoxShape.circle,
            color: depth.isEven ? t.muted : null,
            border: depth.isEven
                ? null
                : Border.all(color: t.muted, width: 1.2),
          ),
        ),
      );
    }
    final contentKids = <Widget>[
      if (inline
          .where((x) => !(x is md.Element && x.tag == 'input'))
          .isNotEmpty)
        _rich(
          _inline(
            inline
                .where((x) => !(x is md.Element && x.tag == 'input'))
                .toList(),
            t.body,
            dir,
            iso: dir == TextDirection.rtl || _hasRtl(inline),
          ),
          t.body,
        ),
      for (final b in blocks)
        b is md.Element && (b.tag == 'ul' || b.tag == 'ol')
            ? _list(b, depth + 1)
            : _node(b, depth + 1),
    ];
    return Directionality(
      textDirection: dir,
      child: Padding(
        padding: const EdgeInsetsDirectional.only(start: 4, top: 2, bottom: 2),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            // Marker column: at least 26 logical px scaled with the text, and
            // never narrower than its content, plus a fixed gap, so "10."
            // or a 2.0x marker cannot touch the item text.
            Builder(
              builder: (c) => ConstrainedBox(
                constraints: BoxConstraints(
                  minWidth: MediaQuery.textScalerOf(c).scale(26),
                ),
                child: Padding(
                  padding: const EdgeInsetsDirectional.only(end: 6),
                  child: Align(
                    alignment: AlignmentDirectional.topStart,
                    widthFactor: 1,
                    child: marker,
                  ),
                ),
              ),
            ),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: contentKids,
              ),
            ),
          ],
        ),
      ),
    );
  }

  Widget _table(md.Element table) {
    final rows = <List<md.Element>>[];
    final headers = <bool>[];
    void collect(md.Element sec, bool head) {
      for (final tr in (sec.children ?? const []).whereType<md.Element>().where(
        (x) => x.tag == 'tr',
      )) {
        rows.add((tr.children ?? const []).whereType<md.Element>().toList());
        headers.add(head);
      }
    }

    for (final sec in (table.children ?? const []).whereType<md.Element>()) {
      if (sec.tag == 'thead') collect(sec, true);
      if (sec.tag == 'tbody') collect(sec, false);
    }
    if (rows.isEmpty) return Text(table.textContent, style: t.body);
    final cols = rows.map((r) => r.length).reduce((a, b) => a > b ? a : b);

    // One direction per table: first strong character (header row first),
    // code and math ignored. It orders the columns and mirrors alignment.
    final tableDir = _resolve(_strongOf([for (final r in rows) ...r]));
    final rtlTable = tableDir == TextDirection.rtl;

    // Markdown alignment is logical: ':---' = start edge of the table,
    // so an Arabic table mirrors an English one with the same rules.
    TextAlign? alignOf(md.Element cell) {
      final s = cell.attributes['style'] ?? cell.attributes['align'] ?? '';
      if (s.contains('center')) return TextAlign.center;
      // physical edge of the start / end of the TABLE direction
      if (s.contains('left')) {
        return rtlTable ? TextAlign.right : TextAlign.left;
      }
      if (s.contains('right')) {
        return rtlTable ? TextAlign.left : TextAlign.right;
      }
      return null;
    }

    const padH = 12.0, padV = 8.0;
    List<TableRow> buildRows(double maxCell, bool wrap) {
      final trs = <TableRow>[];
      for (var r = 0; r < rows.length; r++) {
        final head = headers[r];
        final cells = <Widget>[];
        for (var cidx = 0; cidx < cols; cidx++) {
          if (cidx >= rows[r].length) {
            cells.add(const SizedBox());
            continue;
          }
          final cell = rows[r][cidx];
          final st = head
              ? t.body.copyWith(fontWeight: FontWeight.w600)
              : t.body;
          // Per cell (original isRtlText: RTL letters outnumber Latin); a cell
          // with no letters (numbers, symbols) follows the table.
          final text = cell.textContent;
          final hasLetters = RegExp(r'[A-Za-z\u0590-\u08FF]').hasMatch(text);
          final dir = hasLetters ? tableCellDirection(text) : tableDir;
          final kids = cell.children ?? const <md.Node>[];
          // Align: explicit column alignment, else start of the cell's own
          // direction. Column alignment is read from the header cell so the
          // whole column agrees.
          final colAlign =
              alignOf(rows[0].length > cidx ? rows[0][cidx] : cell) ??
              alignOf(cell);
          cells.add(
            Padding(
              padding: const EdgeInsets.symmetric(
                horizontal: padH,
                vertical: padV,
              ),
              child: ConstrainedBox(
                constraints: BoxConstraints(minWidth: 40, maxWidth: maxCell),
                child: Directionality(
                  textDirection: dir,
                  child: _rich(
                    _inline(
                      kids,
                      st,
                      dir,
                      iso:
                          dir == TextDirection.rtl ||
                          containsRtl(text) ||
                          rtlTable,
                    ),
                    st,
                    align: colAlign,
                  ),
                ),
              ),
            ),
          );
        }
        trs.add(
          TableRow(
            decoration: head ? BoxDecoration(color: t.codeHeaderBg) : null,
            children: cells,
          ),
        );
      }
      return trs;
    }

    final data = <List<String>>[
      for (final r in rows)
        [
          for (var i = 0; i < cols; i++)
            i < r.length
                ? r[i].textContent.replaceAll(RegExp(r'\s+'), ' ').trim()
                : '',
        ],
    ];
    return _TableFrame(
      key: ValueKey('table:${data.hashCode}'),
      tableDir: tableDir,
      theme: t,
      ctx: c,
      data: data,
      rowsBuilder: buildRows,
    );
  }

  // ---- inline ----
  List<InlineSpan> _inline(
    List<md.Node> nodes,
    TextStyle st,
    TextDirection dir, {
    bool? iso,
  }) {
    final isolate = iso ?? dir == TextDirection.rtl;
    final out = <InlineSpan>[];
    for (final n in nodes) {
      if (n is md.Text) {
        out.add(
          TextSpan(
            text: isolate ? isolateLtrTokens(n.text) : n.text,
            style: st,
          ),
        );
        continue;
      }
      final e = n as md.Element;
      final kids = e.children ?? const <md.Node>[];
      switch (e.tag) {
        case 'strong':
          out.add(
            TextSpan(
              children: _inline(
                kids,
                st.copyWith(fontWeight: FontWeight.w700),
                dir,
                iso: isolate,
              ),
            ),
          );
        case 'em':
          out.add(
            TextSpan(
              children: _inline(
                kids,
                st.copyWith(fontStyle: FontStyle.italic),
                dir,
                iso: isolate,
              ),
            ),
          );
        case 'del':
          out.add(
            TextSpan(
              children: _inline(
                kids,
                st.copyWith(decoration: TextDecoration.lineThrough),
                dir,
                iso: isolate,
              ),
            ),
          );
        case 'br':
          out.add(const TextSpan(text: '\n'));
        case 'code':
          final txt = e.textContent;
          // Reference (message.tsx:2219-2226 @82a618d4) draws inline code as a
          // rounded-md chip with mx-0.5 px-1.5 py-0.5. Inline padding and
          // rounded corners need a WidgetSpan, and a WidgetSpan takes the code
          // out of the text run: copying a command would yield U+FFFC instead
          // of the command. In a coding app copy wins, so the code text stays
          // in the run and the chip is a plain background fill. Rounded corners
          // and the reference's padding are a known deviation.
          // LRI/PDI sit outside the styled span: no code background on them.
          out.add(TextSpan(text: lri, style: st));
          out.add(
            TextSpan(
              text: txt,
              style: t.mono.copyWith(
                fontSize: st.fontSize == null
                    ? t.codeFontSize
                    : st.fontSize! * 0.88,
                backgroundColor: t.inlineCodeBg,
                fontWeight: st.fontWeight,
                color: st.color,
              ),
            ),
          );
          out.add(TextSpan(text: pdi, style: st));
        case 'math-inline':
          out.add(
            WidgetSpan(
              alignment: PlaceholderAlignment.baseline,
              baseline: TextBaseline.alphabetic,
              child: Directionality(
                textDirection: TextDirection.ltr,
                child: MathTexCache.build(
                  e.textContent,
                  display: false,
                  theme: t,
                  size: st.fontSize,
                ),
              ),
            ),
          );
        case 'a':
          out.add(_link(e, st, dir, isolate));
        case 'img':
          out.add(WidgetSpan(child: _image(e)));
        case 'input':
          break;
        default:
          out.addAll(_inline(kids, st, dir, iso: isolate));
      }
    }
    return out;
  }

  InlineSpan _link(md.Element e, TextStyle st, TextDirection dir, bool iso) {
    final href = e.attributes['href'] ?? '';
    final label = e.textContent;
    final isHttp = RegExp(r'^https?://', caseSensitive: false).hasMatch(href);
    final linkStyle = st.copyWith(
      color: t.link,
      decoration: TextDecoration.underline,
      decorationColor: t.link,
    );
    if (isHttp) {
      final r = TapGestureRecognizer()..onTap = () => c.onOpenUrl?.call(href);
      _recognizers.add(r);
      return TextSpan(
        children: _inline(e.children ?? const [], linkStyle, dir, iso: iso),
        recognizer: r,
      );
    }
    // Other schemes (javascript:, intent:, data:, ...) are inert text.
    if (RegExp(r'^[a-zA-Z][a-zA-Z\d+.-]*:').hasMatch(href) &&
        !RegExp(
          r'^(file:|[a-zA-Z]:[\\/])',
          caseSensitive: false,
        ).hasMatch(href)) {
      return TextSpan(
        children: _inline(e.children ?? const [], st, dir, iso: iso),
      );
    }
    final resolved = resolveFileLink(
      c.workspacePath,
      href,
      homePath: c.homePath,
    );
    if (resolved == null) {
      // out-of-workspace / unresolvable: inert text, never clickable
      return TextSpan(
        children: _inline(e.children ?? const [], st, dir, iso: iso),
      );
    }
    final title = e.attributes['title'] ?? '';
    if (!streaming && title.startsWith('$citationLinkTitle|')) {
      final parts = title.split('|');
      final art = parts.length > 1 && parts[1].isNotEmpty ? parts[1] : null;
      final kind = resolveCitationPreviewKind(
        artifactKind: art,
        path: resolved.path,
      );
      if (kind != null) {
        final preview = c.documentPreviewBuilder;
        CitationCardData mk(VoidCallback? open) => CitationCardData(
          link: resolved,
          label: label.isEmpty ? resolved.path.split('/').last : label,
          kind: kind,
          purpose: parts.length > 2 && parts[2].isNotEmpty ? parts[2] : null,
          open: open,
        );
        return WidgetSpan(
          alignment: PlaceholderAlignment.middle,
          child: Builder(
            builder: (ctx) {
              final base = mk(null);
              final data = mk(
                preview != null
                    ? () => Navigator.of(ctx).push(
                        ReevPageSlideRoute<void>(
                          builder: (_) => Scaffold(
                            appBar: AppBar(
                              title: Text(
                                base.label,
                                overflow: TextOverflow.ellipsis,
                              ),
                            ),
                            body: SafeArea(child: preview(base)),
                          ),
                        ),
                      )
                    : (c.onOpenFile == null
                          ? null
                          : () => c.onOpenFile!(resolved)),
              );
              return c.citationCardBuilder?.call(data) ??
                  CitationCard(data: data, theme: t);
            },
          ),
        );
      }
    }
    // file chip: pill stays small, the tap area is >= 44x44 (a11y G1).
    final chipLabel = stripBidiControls(
      label.isEmpty ? resolved.path.split('/').last : label,
    );
    return WidgetSpan(
      alignment: PlaceholderAlignment.middle,
      child: Semantics(
        button: true,
        label:
            '${c.labels.file}: $chipLabel${resolved.line != null ? ':${resolved.line}' : ''}',
        excludeSemantics: true,
        onTap: c.onOpenFile == null ? null : () => c.onOpenFile!(resolved),
        child: InkWell(
          onTap: c.onOpenFile == null ? null : () => c.onOpenFile!(resolved),
          borderRadius: BorderRadius.circular(6),
          child: ConstrainedBox(
            constraints: const BoxConstraints(minHeight: 44, minWidth: 44),
            child: Center(
              widthFactor: 1,
              child: Container(
                padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 1),
                decoration: BoxDecoration(
                  color: t.inlineCodeBg,
                  borderRadius: BorderRadius.circular(6),
                ),
                child: Directionality(
                  textDirection: TextDirection.ltr,
                  child: Row(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      ExcludeSemantics(
                        child: Icon(
                          Icons.insert_drive_file_outlined,
                          size: (st.fontSize ?? 14),
                          color: t.link,
                        ),
                      ),
                      const SizedBox(width: 3),
                      Flexible(
                        child: Text(
                          chipLabel,
                          style: st.copyWith(color: t.link),
                          softWrap: true,
                        ),
                      ),
                      if (resolved.line != null)
                        Text(
                          ':${resolved.line}',
                          style: st.copyWith(color: t.muted),
                        ),
                    ],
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

/// LRU cache around flutter_math_fork parsing/layout (design 2.8).
class MathTexCache {
  static final _cache = <String, Widget>{};
  static const _max = 200;
  static int hits = 0, misses = 0, failures = 0;

  static Widget build(
    String src, {
    required bool display,
    required MdTheme theme,
    double? size,
  }) {
    final key =
        '$display|${size ?? theme.fontSize}|${theme.text.toARGB32()}|$src';
    final hit = _cache.remove(key);
    if (hit != null) {
      _cache[key] = hit;
      hits++;
      return hit;
    }
    misses++;
    final w = Math.tex(
      src,
      mathStyle: display ? MathStyle.display : MathStyle.text,
      textStyle: TextStyle(
        color: theme.text,
        fontSize: size ?? theme.fontSize + (display ? 2 : 0),
      ),
      onErrorFallback: (err) {
        failures++;
        return Text(display ? '\$\$$src\$\$' : '\$$src\$', style: theme.mono);
      },
    );
    _cache[key] = w;
    if (_cache.length > _max) _cache.remove(_cache.keys.first);
    return w;
  }

  static void clear() => _cache.clear();
}

/// Code block: header (lang label, copy, wrap toggle) + LTR body. Highlight
/// only when the fence is closed AND the message is not streaming; large
/// blocks tokenise off the UI thread and swap once.
class CodeBlockView extends StatefulWidget {
  const CodeBlockView({
    super.key,
    required this.code,
    required this.lang,
    required this.closed,
    required this.streaming,
    required this.theme,
    required this.ctx,
  });
  final String code, lang;
  final bool closed, streaming;
  final MdTheme theme;
  final MdContext ctx;

  @override
  State<CodeBlockView> createState() => _CodeBlockViewState();
}

class _CodeBlockViewState extends State<CodeBlockView> {
  late bool _wrap;
  TextSpan? _hi;
  String? _hiFor;

  /// The copy button acknowledges with a check for two seconds, then goes back
  /// to the copy glyph (code-block.tsx:484 timeout = 2000, :489 isCopied,
  /// :502-506, :520 `const Icon = isCopied ? CheckIcon : CopyIcon`). Only the
  /// glyph changes: the reference keeps the button's label and aria-label
  /// while the check shows (:525), so this does not touch the tooltip.
  bool _copied = false;
  Timer? _copyTimer;

  @override
  void initState() {
    super.initState();
    _wrap = widget.ctx.forceCodeWrap || widget.ctx.wrapCode;
    _maybeHighlight();
  }

  /// Copy, then acknowledge. While the check is showing a second tap does
  /// nothing, which is the reference's own rule (:502 `if (!isCopied)`) - the
  /// text is already on the clipboard and re-copying it would only restart the
  /// acknowledgement.
  void _copy() {
    if (_copied) return;
    Clipboard.setData(ClipboardData(text: stripBidiControls(widget.code)));
    setState(() => _copied = true);
    _copyTimer?.cancel();
    _copyTimer = Timer(const Duration(seconds: 2), () {
      if (mounted) setState(() => _copied = false);
    });
  }

  @override
  void dispose() {
    _copyTimer?.cancel();
    super.dispose();
  }

  @override
  void didUpdateWidget(CodeBlockView old) {
    super.didUpdateWidget(old);
    _maybeHighlight();
  }

  String get _langLabel =>
      (widget.lang.trim().isEmpty ? 'text' : widget.lang.trim()).toLowerCase();

  bool get _canHighlight =>
      widget.ctx.highlight &&
      widget.closed &&
      !widget.streaming &&
      '\n'.allMatches(widget.code).length < widget.ctx.maxHighlightLines;

  void _maybeHighlight() {
    if (!_canHighlight) {
      _hi = null;
      _hiFor = null;
      return;
    }
    if (_hiFor == widget.code) return;
    _hiFor = widget.code;
    // Sync for small blocks. Large blocks: single swap raw -> highlighted
    // (never back). Tokenising ~5KB takes a few ms; the swap is deferred a
    // microtask so first paint is raw text.
    final code = widget.code;
    if (code.length < 5000) {
      _hi = highlightToSpan(code, widget.lang, widget.theme);
    } else {
      Future<void>.delayed(Duration.zero).then((_) {
        if (!mounted || _hiFor != code) return;
        final s = highlightToSpan(code, widget.lang, widget.theme);
        if (s != null) setState(() => _hi = s);
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    final t = widget.theme;
    final svc = widget.ctx.mermaid;
    if (svc != null &&
        widget.closed &&
        !widget.streaming &&
        isMermaidFence(widget.lang, widget.code)) {
      return MermaidBlock(
        labels: widget.ctx.labels,
        code: widget.code,
        service: svc,
        theme: t,
        fallback: () => CodeBlockView(
          code: widget.code,
          lang: widget.lang,
          closed: true,
          streaming: false,
          theme: t,
          ctx: MdContext(
            workspacePath: widget.ctx.workspacePath,
            wrapCode: widget.ctx.wrapCode,
            forceCodeWrap: widget.ctx.forceCodeWrap,
            highlight: false,
          ),
        ),
      );
    }
    final mermaid = widget.ctx.mermaidBuilder;
    if (mermaid != null &&
        widget.closed &&
        !widget.streaming &&
        isMermaidFence(widget.lang, widget.code)) {
      final w = mermaid(widget.code);
      if (w != null) return w;
    }
    final body = _hi ?? TextSpan(text: widget.code, style: t.mono);
    final canWrap = !widget.ctx.forceCodeWrap;
    final text = Text.rich(body, softWrap: _wrap || widget.ctx.forceCodeWrap);
    return Directionality(
      textDirection: TextDirection.ltr,
      child: RepaintBoundary(
        child: Container(
          decoration: BoxDecoration(
            color: t.codeBg,
            border: Border.all(color: t.border),
            borderRadius: BorderRadius.circular(8),
          ),
          clipBehavior: Clip.antiAlias,
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Container(
                color: t.codeHeaderBg,
                padding: const EdgeInsets.symmetric(
                  horizontal: 10,
                  vertical: 2,
                ),
                child: Row(
                  children: [
                    Icon(
                      reevCodeLangIcon(widget.lang),
                      size: 16,
                      color: t.muted,
                    ),
                    const SizedBox(width: 6),
                    Expanded(
                      child: Text(
                        // Lowercased: the reference's CodeBlockFilename is
                        // `lowercase` (code-block.tsx:205), so a fence tagged
                        // ```Dart reads as `dart` there and did not here.
                        _langLabel,
                        key: const ValueKey('code-lang'),
                        style: t.mono.copyWith(color: t.muted, fontSize: 12),
                      ),
                    ),
                    if (canWrap)
                      IconButton(
                        key: const ValueKey('code-wrap'),
                        iconSize: 18,
                        tooltip: widget.ctx.labels.wrap,
                        icon: Icon(
                          _wrap ? Icons.wrap_text : Icons.swap_horiz,
                          color: t.muted,
                        ),
                        onPressed: () => setState(() => _wrap = !_wrap),
                      ),
                    IconButton(
                      key: const ValueKey('code-copy'),
                      iconSize: 18,
                      tooltip: widget.ctx.labels.copy,
                      icon: Icon(
                        _copied ? Icons.check : Icons.copy,
                        color: t.muted,
                      ),
                      onPressed: _copy,
                    ),
                  ],
                ),
              ),
              Padding(
                padding: const EdgeInsets.all(10),
                child: (_wrap || widget.ctx.forceCodeWrap)
                    ? text
                    : Scrollbar(
                        child: SingleChildScrollView(
                          scrollDirection: Axis.horizontal,
                          child: text,
                        ),
                      ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

String buildMarkdownTableText(List<List<String>> rows) {
  if (rows.isEmpty) return '';
  final n = rows.map((r) => r.length).fold<int>(1, (a, b) => a > b ? a : b);
  String esc(String v) => v
      .replaceAll('\\', '\\\\')
      .replaceAll('|', '\\|')
      .replaceAll(RegExp(r'\r?\n'), '<br>');
  final norm = [
    for (final r in rows)
      [for (var i = 0; i < n; i++) esc(i < r.length ? r[i] : '')],
  ];
  final lines = [norm.first, List.filled(n, '---'), ...norm.skip(1)];
  return lines.map((r) => '| ${r.join(' | ')} |').join('\n');
}

/// UTF-8 BOM so Excel reads Arabic correctly; formula-looking cells are
/// downgraded to text (assistant markdown is untrusted input).
String buildCsvTableText(List<List<String>> rows) {
  String esc(String v) {
    final safe =
        RegExp(r'^[\t\r\n]').hasMatch(v) || RegExp(r'^\s*[=+\-@]').hasMatch(v)
        ? "'$v"
        : v;
    if (!RegExp(r'[",\r\n]').hasMatch(safe)) return safe;
    return '"${safe.replaceAll('"', '""')}"';
  }

  return '\uFEFF${rows.map((r) => r.map(esc).join(',')).join('\r\n')}';
}

/// Rounded table frame + the original's toolbar (copy Markdown, download
/// CSV, preview, plus a cell-wrap toggle), edge shadows on horizontal
/// overflow, and the reference's scroll-area toggle, which widens the frame
/// into the end gutter and slides it into the start gutter as the table
/// scrolls, and is offered only when that would actually gain width
/// (`packages/ui/src/components/ai-elements/markdown-table.tsx:315-344`,
/// `:632-673`, `:1149-1216` @ REEV archive 2026-12-01 (copy c7735821,
/// 26,141 files)). Toolbar sits on the end edge of the table direction.
class _TableFrame extends StatefulWidget {
  const _TableFrame({
    super.key,
    required this.tableDir,
    required this.theme,
    required this.ctx,
    required this.data,
    required this.rowsBuilder,
  });
  final TextDirection tableDir;
  final MdTheme theme;
  final MdContext ctx;
  final List<List<String>> data;
  final List<TableRow> Function(double maxCell, bool wrap) rowsBuilder;

  @override
  State<_TableFrame> createState() => _TableFrameState();
}

class _TableFrameState extends State<_TableFrame> {
  final _scroll = ScrollController();
  final _frameKey = GlobalKey();
  bool _wrap = true;
  bool _more0 = false, _more1 = false; // content beyond start / end edge
  bool _expanded = false; // scroll area widened into the gutters
  bool _canToggle = false; // widening would gain width, or is already on
  double _baseWidth = 0, _startDistance = 0, _endDistance = 0;
  double _borrow = 0; // how far the frame has slid toward the start edge

  @override
  void initState() {
    super.initState();
    _scroll.addListener(_measure);
  }

  @override
  void dispose() {
    _scroll.dispose();
    super.dispose();
  }

  void _measure() {
    if (!mounted) return;
    final has = _scroll.hasClients;
    final p = has ? _scroll.position : null;
    final a = p != null && p.pixels > 1;
    final b = p != null && p.pixels < p.maxScrollExtent - 1;
    // The gutters are measured while the frame is at its natural width. Once
    // expanded the frame has moved, so a fresh measurement would describe the
    // expanded state and the gate would drift; the collapsed numbers stand
    // until the frame is put back.
    if (!_expanded) {
      final g = _measureGutters();
      _baseWidth = g.width;
      _startDistance = g.start;
      _endDistance = g.end;
    }
    final overflow = p != null && p.maxScrollExtent > 1;
    final canToggle =
        _expanded || (overflow && (_endDistance > 1 || _startDistance > 1));
    final borrow = _expanded ? math.min(_startDistance, p?.pixels ?? 0.0) : 0.0;
    if (a != _more0 ||
        b != _more1 ||
        canToggle != _canToggle ||
        borrow != _borrow) {
      setState(() {
        _more0 = a;
        _more1 = b;
        _canToggle = canToggle;
        _borrow = borrow;
      });
    }
  }

  /// Space between the frame and the scroll viewport it sits in, in the
  /// direction of the table: [start] is the gutter the frame can slide into,
  /// [end] the one it can grow into. The reference measures the same two
  /// distances from the frame and root rects (`markdown-table.tsx:315-344`
  /// @ REEV archive 2026-12-01 (copy c7735821, 26,141 files)).
  ({double start, double end, double width}) _measureGutters() {
    final frame = _frameKey.currentContext?.findRenderObject();
    if (frame is! RenderBox || !frame.hasSize) {
      return (start: 0, end: 0, width: 0);
    }
    final width = frame.size.width;
    final origin = frame.localToGlobal(Offset.zero);
    final root = Scrollable.maybeOf(context)?.context.findRenderObject();
    if (root is! RenderBox || !root.hasSize) {
      return (start: 0, end: 0, width: width);
    }
    final rootOrigin = root.localToGlobal(Offset.zero);
    final frameStart = origin.dx, frameEnd = origin.dx + width;
    final rootStart = rootOrigin.dx, rootEnd = rootOrigin.dx + root.size.width;
    final ltr = widget.tableDir == TextDirection.ltr;
    final start = ltr ? frameStart - rootStart : rootEnd - frameEnd;
    final end = ltr ? rootEnd - frameEnd : frameStart - rootStart;
    return (start: math.max(0.0, start), end: math.max(0.0, end), width: width);
  }

  void _toggleExpanded() {
    setState(() {
      _expanded = !_expanded;
      if (!_expanded) _borrow = 0;
    });
    // The frame width and the scroll extent both change with the mode, so the
    // gate is re-measured on the frame that follows; the reference re-measures
    // on toggle for the same reason (`markdown-table.tsx:1149-1170`).
    WidgetsBinding.instance.addPostFrameCallback((_) => _measure());
  }

  /// Collapse and expand arrows point at the edge the table grows toward, so
  /// they swap with the table direction (`markdown-table.tsx:1206-1216`).
  IconData _scrollModeIcon({required bool collapse}) {
    final ltr = widget.tableDir == TextDirection.ltr;
    return collapse != ltr
        ? Icons.keyboard_double_arrow_right
        : Icons.keyboard_double_arrow_left;
  }

  /// Lays the frame out wider than the column it sits in when the scroll area
  /// is expanded, and slides it toward the start edge by as much as has been
  /// scrolled, never past the gutter. The frame keeps its own column width in
  /// the layout, so nothing above it re-flows; only its paint extends.
  Widget _expandedFrame(Widget frame) {
    if (!_expanded || !_canToggle) return frame;
    final target = _baseWidth + _endDistance;
    if (target <= _baseWidth + 1) return frame;
    final dx = widget.tableDir == TextDirection.ltr
        ? -_borrow
        : -_endDistance + _borrow;
    return _GutterFrame(width: target, dx: dx, child: frame);
  }

  void _notify(String m) {
    final n = widget.ctx.onNotify;
    if (n != null) {
      n(m);
    } else {
      ScaffoldMessenger.maybeOf(context)
        ?..hideCurrentSnackBar()
        ..showSnackBar(SnackBar(content: Text(m)));
    }
  }

  Future<void> _copy() async {
    final l = widget.ctx.labels;
    try {
      await Clipboard.setData(
        ClipboardData(
          text: stripBidiControls(buildMarkdownTableText(widget.data)),
        ),
      );
      if (mounted) _notify(l.tableCopied);
    } catch (e) {
      if (mounted)
        _notify(l.tableCopyFailedOf?.call('$e') ?? l.tableCopyFailed);
    }
  }

  Future<void> _download() async {
    final save = widget.ctx.onSaveTable;
    if (save == null) return;
    try {
      await save('table.csv', buildCsvTableText(widget.data));
    } catch (_) {
      if (mounted) _notify(widget.ctx.labels.tableDownloadFailed);
    }
  }

  void _preview() {
    final l = widget.ctx.labels;
    Navigator.of(context).push(
      ReevPageSlideRoute<void>(
        fullscreenDialog: true,
        builder: (_) => Directionality(
          textDirection: widget.tableDir,
          child: Scaffold(
            backgroundColor: widget.theme.codeBg,
            appBar: AppBar(
              title: Text(l.tablePreviewTitle),
              leading: IconButton(
                tooltip: l.close,
                icon: const Icon(Icons.close),
                onPressed: () => Navigator.of(context).pop(),
              ),
            ),
            body: SafeArea(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Padding(
                    padding: const EdgeInsets.symmetric(
                      horizontal: 16,
                      vertical: 8,
                    ),
                    child: Text(
                      l.tablePreviewDescription,
                      style: widget.theme.body.copyWith(
                        color: widget.theme.muted,
                      ),
                    ),
                  ),
                  Expanded(
                    child: SingleChildScrollView(
                      child: SingleChildScrollView(
                        scrollDirection: Axis.horizontal,
                        padding: const EdgeInsets.all(16),
                        child: _tableBody(424, true, border: true),
                      ),
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }

  Widget _tableBody(double maxCell, bool wrap, {bool border = false}) {
    final t = widget.theme;
    // faint hairlines, theme-aware; the outer frame keeps the stronger border
    final inner = BorderSide(
      color: t.border.withValues(alpha: 0.55),
      width: 0.75,
    );
    // Wrap off means "let the long cell be one line and scroll the table".
    // A flexed intrinsic column cannot do that: Table shrinks flexible columns
    // to the width it is given, so the cell stayed narrower than its text and
    // wrapped anyway (measured 473.2px for 583.7px of text). With wrap off the
    // columns take their own intrinsic width instead, the table grows past the
    // frame, and the horizontal scroll view does the rest.
    final table = IntrinsicWidth(
      child: Table(
        defaultColumnWidth: wrap
            ? const IntrinsicColumnWidth(flex: 1)
            : const IntrinsicColumnWidth(),
        defaultVerticalAlignment: TableCellVerticalAlignment.top,
        border: TableBorder(horizontalInside: inner, verticalInside: inner),
        children: widget.rowsBuilder(maxCell, wrap),
      ),
    );
    if (!border) return table;
    return Container(
      decoration: BoxDecoration(
        border: Border.all(color: t.border),
        borderRadius: BorderRadius.circular(12),
      ),
      clipBehavior: Clip.antiAlias,
      child: table,
    );
  }

  Widget _btn(String label, IconData icon, VoidCallback onTap) {
    final t = widget.theme;
    return Semantics(
      button: true,
      label: label,
      excludeSemantics: true,
      onTap: onTap,
      child: Tooltip(
        message: label,
        child: InkResponse(
          onTap: onTap,
          radius: 24,
          child: SizedBox(
            width: 48,
            height: 48,
            child: Center(child: Icon(icon, size: 18, color: t.muted)),
          ),
        ),
      ),
    );
  }

  Widget _shadow(bool start) {
    final t = widget.theme;
    final c = const Color(0x26000000);
    return Positioned.directional(
      textDirection: widget.tableDir,
      top: 0,
      bottom: 0,
      start: start ? 0 : null,
      end: start ? null : 0,
      width: 18,
      child: IgnorePointer(
        child: DecoratedBox(
          key: ValueKey(start ? 'table-shadow-start' : 'table-shadow-end'),
          decoration: BoxDecoration(
            gradient: LinearGradient(
              begin: start
                  ? AlignmentDirectional.centerStart
                  : AlignmentDirectional.centerEnd,
              end: start
                  ? AlignmentDirectional.centerEnd
                  : AlignmentDirectional.centerStart,
              colors: [
                t.border.withValues(alpha: 0.9).withAlpha(0x66),
                c.withAlpha(0),
              ],
            ),
          ),
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final t = widget.theme;
    final l = widget.ctx.labels;
    return Directionality(
      textDirection: widget.tableDir,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Row(
            key: const ValueKey('table-toolbar'),
            mainAxisAlignment: MainAxisAlignment.end,
            children: [
              _btn(l.tableCopy, Icons.copy, _copy),
              if (widget.ctx.onSaveTable != null)
                _btn(l.tableDownload, Icons.download, _download),
              _btn(
                l.tableWrap,
                _wrap ? Icons.wrap_text : Icons.swap_horiz,
                () => setState(() => _wrap = !_wrap),
              ),
              if (_canToggle)
                _btn(
                  _expanded ? l.tableCollapseScroll : l.tableExpandScroll,
                  _scrollModeIcon(collapse: _expanded),
                  _toggleExpanded,
                ),
              _btn(l.tablePreview, Icons.open_in_full, _preview),
            ],
          ),
          _expandedFrame(
            KeyedSubtree(
              key: _frameKey,
              child: Container(
                key: const ValueKey('table-frame'),
                decoration: BoxDecoration(
                  border: Border.all(color: t.border),
                  borderRadius: BorderRadius.circular(12),
                ),
                clipBehavior: Clip.antiAlias,
                child: LayoutBuilder(
                  builder: (context, box) {
                    WidgetsBinding.instance.addPostFrameCallback(
                      (_) => _measure(),
                    );
                    return Stack(
                      children: [
                        Scrollbar(
                          controller: _scroll,
                          child: SingleChildScrollView(
                            controller: _scroll,
                            scrollDirection: Axis.horizontal,
                            child: ConstrainedBox(
                              // min-w-full: narrow tables fill the frame. With wrap
                              // off the table must be free to grow past the frame
                              // instead, or its columns get squeezed back to the
                              // frame width and the long cell wraps (or clips)
                              // anyway - which is exactly what the wrap toggle is
                              // supposed to stop.
                              constraints: BoxConstraints(
                                minWidth: _wrap ? box.maxWidth : 0,
                              ),
                              child: _tableBody(
                                _wrap
                                    ? (box.maxWidth * 0.62).clamp(140.0, 424.0)
                                    : 4000,
                                _wrap,
                              ),
                            ),
                          ),
                        ),
                        if (_more0) _shadow(true),
                        if (_more1) _shadow(false),
                      ],
                    );
                  },
                ),
              ),
            ),
          ),
        ],
      ),
    );
  }
}

/// Lays [child] out at [width] and paints it shifted by [dx], so a table can
/// take the gutters beside the column it lives in without anything above it
/// re-flowing. Flutter has no negative margin, and an [OverflowBox] cannot
/// stand in: the timeline hands its children unbounded height, and an
/// overflow box inside an unbounded parent has no height to report.
class _GutterFrame extends SingleChildRenderObjectWidget {
  const _GutterFrame({
    required this.width,
    required this.dx,
    required super.child,
  });

  final double width;
  final double dx;

  @override
  _RenderGutterFrame createRenderObject(BuildContext context) =>
      _RenderGutterFrame(width: width, dx: dx);

  @override
  void updateRenderObject(
    BuildContext context,
    _RenderGutterFrame renderObject,
  ) {
    renderObject
      ..width = width
      ..dx = dx;
  }
}

class _RenderGutterFrame extends RenderProxyBox {
  _RenderGutterFrame({required double width, required double dx})
    : _width = width,
      _dx = dx;

  double get width => _width;
  double _width;
  set width(double value) {
    if (value == _width) return;
    _width = value;
    markNeedsLayout();
  }

  double get dx => _dx;
  double _dx;
  set dx(double value) {
    if (value == _dx) return;
    _dx = value;
    markNeedsPaint();
  }

  @override
  void performLayout() {
    final child = this.child;
    if (child == null) {
      size = constraints.smallest;
      return;
    }
    child.layout(
      BoxConstraints(
        minWidth: _width,
        maxWidth: _width,
        minHeight: constraints.minHeight,
        maxHeight: constraints.maxHeight,
      ),
      parentUsesSize: true,
    );
    size = constraints.constrain(
      Size(
        constraints.hasBoundedWidth ? constraints.maxWidth : _width,
        child.size.height,
      ),
    );
  }

  @override
  void paint(PaintingContext context, Offset offset) {
    final child = this.child;
    if (child != null) context.paintChild(child, offset + Offset(_dx, 0));
  }

  @override
  bool hitTestChildren(BoxHitTestResult result, {required Offset position}) {
    final child = this.child;
    return child?.hitTest(result, position: position - Offset(_dx, 0)) ?? false;
  }
}
