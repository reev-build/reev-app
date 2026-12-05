import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_diff_viewer/reev_diff_viewer.dart';

import 'models.dart';
import 'strings.dart';

enum HunkDecision { pending, approved, rejected }

enum _RowKind { header, line, collapsed }

class _Row {
  const _Row.header(this.hunk)
    : kind = _RowKind.header,
      line = null,
      count = 0,
      block = -1;
  const _Row.line(this.hunk, this.line)
    : kind = _RowKind.line,
      count = 0,
      block = -1;
  const _Row.collapsed(this.hunk, this.count, this.block)
    : kind = _RowKind.collapsed,
      line = null;
  final _RowKind kind;
  final int hunk;
  final DiffLine? line;
  final int count;
  final int block;
}

/// Unified diff for one file with review controls: collapsed unchanged
/// regions (tap to expand), per-hunk approve / reject, and prev/next hunk
/// jump. Rows have fixed heights so jump offsets are exact in a virtualized
/// list. Code is LTR; chrome follows the ambient direction.
///
/// Semantics of the decision are the host's: "reject" on an applied change
/// means revert (`git apply -R` of that hunk's patch), "approve" keeps it.
class ReevHunkReview extends StatefulWidget {
  const ReevHunkReview({
    super.key,
    required this.file,
    required this.decisions,
    required this.onDecision,
    this.onComment,
    this.contextKeep = 3,
    this.lineHeight = 20,
  });
  final DiffFile file;
  final Map<int, HunkDecision> decisions;
  final void Function(int hunk, HunkDecision decision) onDecision;

  /// Comment on a hunk (header button, [line] null) or on one line (long
  /// press). Null hides both affordances.
  final void Function(int hunk, DiffLine? line)? onComment;

  /// Context lines kept on each side of a change; longer runs collapse.
  final int contextKeep;
  final double lineHeight;

  @override
  State<ReevHunkReview> createState() => _ReevHunkReviewState();
}

class _ReevHunkReviewState extends State<ReevHunkReview> {
  static const _headerH = 56.0;
  static const _collapsedH = 40.0;
  final _scroll = ScrollController();
  final Set<String> _expanded = {};
  int _current = -1;

  @override
  void dispose() {
    _scroll.dispose();
    super.dispose();
  }

  List<_Row> _rows() {
    final out = <_Row>[];
    final keep = widget.contextKeep;
    for (var h = 0; h < widget.file.hunks.length; h++) {
      out.add(_Row.header(h));
      final lines = widget.file.hunks[h].lines;
      var i = 0;
      while (i < lines.length) {
        if (lines[i].kind != DiffLineKind.context) {
          out.add(_Row.line(h, lines[i++]));
          continue;
        }
        var j = i;
        while (j < lines.length && lines[j].kind == DiffLineKind.context) {
          j++;
        }
        final run = j - i;
        final first = i == 0, last = j == lines.length;
        final head = first ? 0 : keep;
        final tail = last ? 0 : keep;
        final key = '$h:$i';
        if (run > head + tail + 1 && !_expanded.contains(key)) {
          for (var k = i; k < i + head; k++) {
            out.add(_Row.line(h, lines[k]));
          }
          out.add(_Row.collapsed(h, run - head - tail, i));
          for (var k = j - tail; k < j; k++) {
            out.add(_Row.line(h, lines[k]));
          }
        } else {
          for (var k = i; k < j; k++) {
            out.add(_Row.line(h, lines[k]));
          }
        }
        i = j;
      }
    }
    return out;
  }

  double _height(_Row r) => switch (r.kind) {
    _RowKind.header => _headerH,
    _RowKind.line => widget.lineHeight,
    _RowKind.collapsed => _collapsedH,
  };

  void _jump(int delta, List<_Row> rows) {
    final n = widget.file.hunks.length;
    if (n == 0) return;
    final next = (_current + delta).clamp(0, n - 1);
    var off = 0.0;
    for (final r in rows) {
      if (r.kind == _RowKind.header && r.hunk == next) break;
      off += _height(r);
    }
    setState(() => _current = next);
    final max = _scroll.hasClients ? _scroll.position.maxScrollExtent : off;
    _scroll.animateTo(
      off.clamp(0, max),
      duration: context.motion.effective(context.motion.base),
      curve: context.motion.curve,
    );
  }

  @override
  Widget build(BuildContext context) {
    final s = CodeStrings.of(context);
    final colors = context.colors;
    final type = context.typography;
    final rows = _rows();
    final n = widget.file.hunks.length;
    final maxChars = widget.file.hunks
        .expand((h) => h.lines)
        .fold<int>(0, (m, l) => l.content.length > m ? l.content.length : m);
    final cw = (type.monoBase.fontSize ?? 13) * 0.6;
    Widget nav(IconData i, String tip, VoidCallback? f) => Semantics(
      button: true,
      enabled: f != null,
      label: tip,
      excludeSemantics: true,
      child: ReevFocusRing(
        child: InkWell(
          borderRadius: context.shape.fullRadius,
          onTap: f,
          child: SizedBox(
            width: 44,
            height: 44,
            child: Icon(
              i,
              size: 20,
              color: f == null ? colors.foregroundSubtlest : colors.foreground,
            ),
          ),
        ),
      ),
    );
    return Column(
      children: [
        Container(
          padding: const EdgeInsetsDirectional.symmetric(
            horizontal: ReevSpacing.s2,
          ),
          decoration: BoxDecoration(
            color: colors.surface,
            border: Border(bottom: BorderSide(color: colors.border)),
          ),
          child: Row(
            children: [
              Expanded(
                child: Semantics(
                  liveRegion: true,
                  child: Text(
                    n == 0
                        ? ''
                        : s.t('hunk', {
                            'i': '${_current < 0 ? 0 : _current + 1}',
                            'n': '$n',
                          }),
                    style: type.base.copyWith(color: colors.foregroundSubtle),
                  ),
                ),
              ),
              nav(
                Icons.keyboard_arrow_up,
                s.t('prevHunk'),
                n == 0 || _current <= 0 ? null : () => _jump(-1, rows),
              ),
              nav(
                Icons.keyboard_arrow_down,
                s.t('nextHunk'),
                n == 0 || _current >= n - 1 ? null : () => _jump(1, rows),
              ),
            ],
          ),
        ),
        Expanded(
          child: LayoutBuilder(
            builder: (context, box) {
              final w = (60 + (maxChars + 2) * cw).clamp(
                box.maxWidth,
                double.infinity,
              );
              return ListView.builder(
                controller: _scroll,
                itemCount: rows.length,
                itemExtentBuilder: (i, _) => _height(rows[i]),
                itemBuilder: (context, i) {
                  final r = rows[i];
                  switch (r.kind) {
                    case _RowKind.header:
                      return _header(context, s, r.hunk, n);
                    case _RowKind.collapsed:
                      return _collapsedRow(context, s, r);
                    case _RowKind.line:
                      return _line(context, r.line!, w, r.hunk);
                  }
                },
              );
            },
          ),
        ),
      ],
    );
  }

  Widget _header(BuildContext context, CodeStrings s, int h, int n) {
    final colors = context.colors;
    final t = context.typography;
    final hunk = widget.file.hunks[h];
    final d = widget.decisions[h] ?? HunkDecision.pending;
    final added = hunk.lines.where((l) => l.kind == DiffLineKind.added).length;
    final removed = hunk.lines
        .where((l) => l.kind == DiffLineKind.removed)
        .length;
    ReevButton btn(String key, HunkDecision target, ReevButtonVariant v) =>
        ReevButton(
          label: s.t(key),
          size: ReevButtonSize.compact,
          variant: d == target ? ReevButtonVariant.primary : v,
          onPressed: () =>
              widget.onDecision(h, d == target ? HunkDecision.pending : target),
        );
    return Semantics(
      container: true,
      selected: _current == h,
      child: Container(
        height: _headerH,
        padding: const EdgeInsetsDirectional.symmetric(
          horizontal: ReevSpacing.s3,
        ),
        decoration: BoxDecoration(
          color: colors.surface,
          border: Border(
            top: BorderSide(color: colors.border),
            bottom: BorderSide(color: colors.border),
          ),
        ),
        child: Row(
          children: [
            Expanded(
              child: Column(
                mainAxisAlignment: MainAxisAlignment.center,
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    s.t('hunk', {'i': '${h + 1}', 'n': '$n'}),
                    style: t.base.copyWith(
                      color: colors.foreground,
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                  Align(
                    alignment: AlignmentDirectional.centerStart,
                    child: Directionality(
                      textDirection: TextDirection.ltr,
                      child: Row(
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          Text(
                            '\u2066+$added\u2069',
                            style: t.sm.copyWith(
                              color: colors.diffAddedText(colors.surface),
                            ),
                          ),
                          const SizedBox(width: ReevSpacing.s2),
                          Text(
                            '\u2066-$removed\u2069',
                            style: t.sm.copyWith(
                              color: colors.diffRemovedText(colors.surface),
                            ),
                          ),
                          if (d != HunkDecision.pending) ...[
                            const SizedBox(width: ReevSpacing.s2),
                            Text(
                              s.t(
                                d == HunkDecision.approved
                                    ? 'approved'
                                    : 'rejected',
                              ),
                              style: t.sm.copyWith(
                                color: colors.foregroundSubtle,
                              ),
                            ),
                          ],
                        ],
                      ),
                    ),
                  ),
                ],
              ),
            ),
            if (widget.onComment != null)
              Semantics(
                button: true,
                label: s.t('comment'),
                excludeSemantics: true,
                child: ReevFocusRing(
                  child: InkWell(
                    borderRadius: context.shape.fullRadius,
                    onTap: () => widget.onComment!(h, null),
                    child: SizedBox(
                      width: 44,
                      height: 44,
                      child: Icon(
                        Icons.add_comment_outlined,
                        size: 20,
                        color: colors.foreground,
                      ),
                    ),
                  ),
                ),
              ),
            btn('approve', HunkDecision.approved, ReevButtonVariant.secondary),
            const SizedBox(width: 6),
            btn('reject', HunkDecision.rejected, ReevButtonVariant.secondary),
          ],
        ),
      ),
    );
  }

  Widget _collapsedRow(BuildContext context, CodeStrings s, _Row r) {
    final colors = context.colors;
    final label = s.t('unchanged', {'n': '${r.count}'});
    return Semantics(
      button: true,
      label: label,
      excludeSemantics: true,
      child: ReevFocusRing(
        child: InkWell(
          onTap: () => setState(() => _expanded.add('${r.hunk}:${r.block}')),
          child: Container(
            height: _collapsedH,
            alignment: Alignment.center,
            color: colors.surface,
            child: Row(
              mainAxisAlignment: MainAxisAlignment.center,
              children: [
                Icon(
                  Icons.unfold_more,
                  size: 16,
                  color: colors.foregroundSubtle,
                ),
                const SizedBox(width: 6),
                Text(
                  label,
                  style: context.typography.sm.copyWith(
                    color: colors.foregroundSubtle,
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }

  Widget _line(BuildContext context, DiffLine l, double width, int hunk) {
    final colors = context.colors;
    final type = context.typography;
    final tint = switch (l.kind) {
      DiffLineKind.added => colors.diffAddedLine(),
      DiffLineKind.removed => colors.diffRemovedLine(),
      DiffLineKind.context => null,
    };
    final bar = switch (l.kind) {
      DiffLineKind.added => colors.diffAdded,
      DiffLineKind.removed => colors.diffRemoved,
      DiffLineKind.context => Colors.transparent,
    };
    final onComment = widget.onComment;
    final row = Directionality(
      textDirection: TextDirection.ltr,
      child: SingleChildScrollView(
        scrollDirection: Axis.horizontal,
        physics: const NeverScrollableScrollPhysics(),
        child: Container(
          width: width,
          height: widget.lineHeight,
          color: tint,
          child: Row(
            children: [
              Container(width: 3, color: bar),
              SizedBox(
                width: 44,
                child: Padding(
                  padding: const EdgeInsetsDirectional.only(
                    end: ReevSpacing.s2,
                  ),
                  child: Text(
                    l.displayNumber?.toString() ?? '',
                    textAlign: TextAlign.end,
                    style: type.monoBase.copyWith(
                      color: colors.foregroundSubtlest,
                    ),
                  ),
                ),
              ),
              Expanded(
                child: Text(
                  isolateRtlRuns(l.content),
                  maxLines: 1,
                  softWrap: false,
                  overflow: TextOverflow.clip,
                  style: type.monoBase.copyWith(color: colors.foreground),
                ),
              ),
            ],
          ),
        ),
      ),
    );
    if (onComment == null) return row;
    return GestureDetector(
      behavior: HitTestBehavior.opaque,
      onLongPress: () => onComment(hunk, l),
      child: row,
    );
  }
}
