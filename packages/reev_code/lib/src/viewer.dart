import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'models.dart';
import 'palettes.dart';

/// The style for one token. With no [palette] this is the design tokens the
/// surfaces have always used; with one, the colours come from the Appearance >
/// Code theme the reader picked, and the weights and italics stay ours.
///
/// Only the token colours move: the surface behind the code stays ours, which
/// is also what the reference does - it sets `--diffs-bg` to its own
/// `var(--color-background)` (components/ui/code-viewer.tsx:716) and takes only
/// the theme's token colours.
TextStyle codeSpanStyle(
  BuildContext context,
  CodeTokenKind k, {
  double? fontSize,
  CodePalette? palette,
}) {
  final c = context.colors;
  final base = context.typography.monoBase.copyWith(
    color: palette?.foreground ?? c.foreground,
    fontSize: fontSize,
  );
  if (palette != null) {
    return base.copyWith(
      color: codePaletteColor(palette, k),
      fontWeight: k == CodeTokenKind.keyword ? FontWeight.w600 : null,
      fontStyle: k == CodeTokenKind.comment ? FontStyle.italic : null,
    );
  }
  return switch (k) {
    CodeTokenKind.plain ||
    CodeTokenKind.punctuation ||
    CodeTokenKind.operator => base,
    CodeTokenKind.keyword => base.copyWith(
      color: c.gitDescendant,
      fontWeight: FontWeight.w600,
    ),
    CodeTokenKind.string => base.copyWith(color: c.gitAdded),
    CodeTokenKind.comment => base.copyWith(
      color: c.foregroundSubtle,
      fontStyle: FontStyle.italic,
    ),
    CodeTokenKind.number => base.copyWith(color: c.gitModified),
    CodeTokenKind.type => base.copyWith(color: c.gitRenamed),
    CodeTokenKind.function => base.copyWith(color: c.brand),
    CodeTokenKind.variable => base,
  };
}

/// Builds a TextSpan for [line] with [spans] applied.
TextSpan buildCodeSpan(
  BuildContext context,
  String line,
  List<CodeSpan> spans, {
  double? fontSize,
  CodePalette? palette,
}) {
  final base = codeSpanStyle(
    context,
    CodeTokenKind.plain,
    fontSize: fontSize,
    palette: palette,
  );
  if (spans.isEmpty) return TextSpan(text: isolateRtlRuns(line), style: base);
  final out = <TextSpan>[];
  var i = 0;
  for (final s in spans) {
    final a = s.start.clamp(0, line.length);
    final b = s.end.clamp(a, line.length);
    if (a > i) {
      out.add(
        TextSpan(text: isolateRtlRuns(line.substring(i, a)), style: base),
      );
    }
    if (b > a) {
      out.add(
        TextSpan(
          text: isolateRtlRuns(line.substring(a, b)),
          style: codeSpanStyle(
            context,
            s.kind,
            fontSize: fontSize,
            palette: palette,
          ),
        ),
      );
    }
    i = b;
  }
  if (i < line.length) {
    out.add(TextSpan(text: isolateRtlRuns(line.substring(i)), style: base));
  }
  return TextSpan(children: out, style: base);
}

/// Virtualized read-only line viewer. Fixed line height so scroll extent is
/// exact; lines and spans load in windows of [windowSize] through the
/// [CodeLineSource] / [CodeHighlighter] plug points and are cached. Code is
/// always LTR with the gutter on the physical left (matches the diff viewer);
/// Arabic text inside comments and strings uses the normal bidi algorithm.
class ReevCodeViewer extends StatefulWidget {
  const ReevCodeViewer({
    super.key,
    required this.source,
    required this.path,
    this.highlighter,
    this.diagnostics = const [],
    this.lineHeight = 20,
    this.windowSize = 64,
    this.highlightedLine,
    this.onLineTap,
    this.controller,
    this.showLineNumbers = true,
    this.wrapLongLines = false,
    this.fontSize,
    this.palette,
  });
  final CodeLineSource source;
  final String path;
  final CodeHighlighter? highlighter;
  final List<CodeDiagnostic> diagnostics;
  final double lineHeight;
  final int windowSize;

  /// 0-based line drawn with the selected tint (jump target, find hit).
  final int? highlightedLine;

  /// When set, rows grow to a 44 px tap target and carry a button label.
  final ValueChanged<int>? onLineTap;
  final ScrollController? controller;

  /// Appearance > Code: hide the gutter, or let long lines wrap inside the
  /// pane's width instead of scrolling sideways. The defaults are the
  /// rendering this viewer had before the switches were wired.
  final bool showLineNumbers;
  final bool wrapLongLines;

  /// Appearance > Code size. Null keeps the typography's mono size, which is
  /// what every caller rendered before the setting was wired.
  final double? fontSize;

  /// Appearance > Code theme. Null keeps the design tokens every caller
  /// rendered before the theme selects were wired.
  final CodePalette? palette;

  @override
  State<ReevCodeViewer> createState() => _ReevCodeViewerState();
}

class _ReevCodeViewerState extends State<ReevCodeViewer> {
  final Map<int, String> _lines = {};
  final Map<int, List<CodeSpan>> _spans = {};
  final Set<int> _requested = {};
  double _maxChars = 0;

  @override
  void didUpdateWidget(covariant ReevCodeViewer old) {
    super.didUpdateWidget(old);
    if (old.source != widget.source ||
        old.source.revision != widget.source.revision ||
        old.path != widget.path) {
      _lines.clear();
      _spans.clear();
      _requested.clear();
      _maxChars = 0;
    }
  }

  void _ensure(int i) {
    final w = widget.windowSize;
    final win = i ~/ w;
    if (!_requested.add(win)) return;
    final start = win * w;
    final end = (start + w).clamp(0, widget.source.lineCount);
    final revision = widget.source.revision;
    Future.microtask(() async {
      final lines = await widget.source.read(start, end);
      if (!mounted || revision != widget.source.revision) return;
      List<List<CodeSpan>> sp = const [];
      try {
        sp =
            await widget.highlighter?.spans(widget.path, start, end) ??
            const [];
      } catch (_) {}
      if (!mounted || revision != widget.source.revision) return;
      setState(() {
        for (var k = 0; k < lines.length; k++) {
          _lines[start + k] = lines[k];
          if (lines[k].length > _maxChars) {
            _maxChars = lines[k].length.toDouble();
          }
          if (k < sp.length) _spans[start + k] = sp[k];
        }
      });
    });
  }

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final type = context.typography;
    final n = widget.source.lineCount;
    final digits = n.toString().length.clamp(2, 7);
    final probe = TextPainter(
      text: TextSpan(
        text: 'M',
        style: type.monoBase.copyWith(fontSize: widget.fontSize),
      ),
      textDirection: TextDirection.ltr,
    )..layout();
    final cw = probe.width;
    final gutterW = widget.showLineNumbers ? digits * cw + 20 : 0.0;
    final sev = <int, CodeSeverity>{
      for (final d in widget.diagnostics)
        if (d.severity == CodeSeverity.error ||
            !_hasError(widget.diagnostics, d.line))
          d.line: d.severity,
    };
    return Directionality(
      textDirection: TextDirection.ltr,
      child: Semantics(
        label: widget.path,
        container: true,
        child: LayoutBuilder(
          builder: (context, box) {
            final wrap = widget.wrapLongLines;
            final width = wrap
                ? box.maxWidth
                : (gutterW + (_maxChars + 2) * cw).clamp(
                    box.maxWidth,
                    double.infinity,
                  );
            return SingleChildScrollView(
              scrollDirection: Axis.horizontal,
              child: SizedBox(
                width: width,
                height: box.maxHeight.isFinite ? box.maxHeight : null,
                child: ListView.builder(
                  controller: widget.controller,
                  itemCount: n,
                  // A wrapped row is as tall as its text, so the fixed extent
                  // (and the exact jump target it gives) only holds unwrapped.
                  itemExtent: wrap
                      ? null
                      : widget.onLineTap == null
                      ? widget.lineHeight
                      : (widget.lineHeight < 44 ? 44 : widget.lineHeight),
                  itemBuilder: (context, i) {
                    _ensure(i);
                    final line = _lines[i];
                    final hl = widget.highlightedLine == i;
                    final s = sev[i];
                    final row = Container(
                      color: hl ? colors.selected : null,
                      padding: widget.showLineNumbers
                          ? null
                          : const EdgeInsetsDirectional.only(
                              start: ReevSpacing.s2,
                            ),
                      child: Row(
                        crossAxisAlignment: wrap
                            ? CrossAxisAlignment.start
                            : CrossAxisAlignment.center,
                        children: [
                          if (widget.showLineNumbers)
                            Container(
                              width: gutterW,
                              padding: const EdgeInsetsDirectional.only(
                                end: ReevSpacing.s2,
                              ),
                              alignment: AlignmentDirectional.centerEnd,
                              decoration: s == null
                                  ? null
                                  : BoxDecoration(
                                      border: BorderDirectional(
                                        start: BorderSide(
                                          width: 3,
                                          color: s == CodeSeverity.error
                                              ? colors.destructive
                                              : colors.warning,
                                        ),
                                      ),
                                    ),
                              child: Text(
                                '${i + 1}',
                                style: type.monoBase.copyWith(
                                  color: colors.foregroundSubtlest,
                                  fontSize: widget.fontSize,
                                ),
                              ),
                            ),
                          Expanded(
                            child: line == null
                                ? const SizedBox.shrink()
                                : Text.rich(
                                    buildCodeSpan(
                                      context,
                                      line,
                                      _spans[i] ?? const [],
                                      fontSize: widget.fontSize,
                                      palette: widget.palette,
                                    ),
                                    maxLines: wrap ? null : 1,
                                    softWrap: wrap,
                                    overflow: TextOverflow.clip,
                                  ),
                          ),
                        ],
                      ),
                    );
                    if (widget.onLineTap == null) return row;
                    final text = line ?? '';
                    return Semantics(
                      button: true,
                      label: '${i + 1}: $text',
                      excludeSemantics: true,
                      child: InkWell(
                        onTap: () => widget.onLineTap!(i),
                        child: Align(
                          alignment: AlignmentDirectional.centerStart,
                          child: row,
                        ),
                      ),
                    );
                  },
                ),
              ),
            );
          },
        ),
      ),
    );
  }
}

bool _hasError(List<CodeDiagnostic> d, int line) =>
    d.any((x) => x.line == line && x.severity == CodeSeverity.error);
