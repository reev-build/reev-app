import 'dart:async';
import 'package:flutter/scheduler.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import '../l10n/strings.dart';
import '../model/rows.dart';
import 'bidi.dart';
import 'group_open_memo.dart';

/// Reasoning row, ported from the reference `components/ai-elements/
/// reasoning.tsx` (wired in ConversationRowView.tsx ReasoningRowView).
///
/// Collapsed by default, also while streaming. Streaming and collapsed: the
/// label is "Thinking" with a gradient sweep (the icon stays static, a spinner
/// would hold render resources for the whole stream), followed by a rolling
/// one-line tail of the thought, scrolled to its end, with a 16px fade at both
/// edges when it overflows. Opened: "Thought · N seconds" (ticking while
/// streaming) over the text in a box capped at 240px (max-h-60) that scrolls,
/// fades at the edges that have more, and follows the bottom while the thought
/// grows until the user scrolls away. The text stays mounted after the first
/// open, so reopening costs no rebuild (the reference's phone-jank fix).
class ThoughtRow extends StatefulWidget {
  const ThoughtRow({super.key, required this.row});
  final ReasoningRow row;
  @override
  State<ThoughtRow> createState() => _ThoughtRowState();
}

/// Reference max-h-60.
const double kThoughtMaxHeight = 240;

/// Reference scrollMask.ts: 24px edge, 1px threshold.
const double kThoughtMaskEdge = 24;
const double _maskThreshold = 1;

/// Reference REASONING_BOTTOM_LOCK_DISTANCE_PX.
const double _bottomLock = 2;

/// Reference reasoning.tsx resolveReasoningStreamingSummary: the last
/// non-empty line, trimmed. Null when there is none.
String? thoughtTailLine(String text) {
  final lines = text.replaceAll(RegExp(r'\r\n?'), '\n').split('\n');
  for (var i = lines.length - 1; i >= 0; i--) {
    final t = lines[i].trim();
    if (t.isNotEmpty) return t;
  }
  return null;
}

class _ThoughtRowState extends State<ThoughtRow> {
  bool _open = false;

  /// Content mounts on the first open and stays mounted after.
  bool _everOpened = false;
  Timer? _tick;
  DateTime? _localStart;

  final ScrollController _scroll = ScrollController();
  bool _follow = true;
  bool _showTop = false;
  bool _showBottom = false;

  final ScrollController _tailScroll = ScrollController();
  bool _tailOverflows = false;

  GroupOpenStore? _memo;
  String get _memoKey => 'thought:${widget.row.id}';

  @override
  void initState() {
    super.initState();
    // A row remounted after scrolling out of the lazy list comes back as the
    // reader left it (same memo the turn groups use).
    _memo = GroupOpenMemo.maybeOf(context);
    final saved = _memo?.get(_memoKey);
    if (saved != null) {
      _open = saved.open;
      _everOpened = saved.open;
    }
    _sync();
  }

  @override
  void didUpdateWidget(ThoughtRow old) {
    super.didUpdateWidget(old);
    _sync();
    if (old.row.text != widget.row.text) _afterGrowth();
  }

  /// The duration only ticks while the thought streams and is open: a
  /// collapsed streaming row shows the tail instead, so nothing needs a
  /// per-second rebuild.
  void _sync() {
    final r = widget.row;
    if (r.streaming) {
      _localStart ??= r.createdAt ?? DateTime.now();
    }
    final want = r.streaming && _open;
    if (want && _tick == null) {
      _tick = Timer.periodic(const Duration(seconds: 1), (_) {
        if (mounted) setState(() {});
      });
    } else if (!want) {
      _tick?.cancel();
      _tick = null;
    }
  }

  @override
  void dispose() {
    _tick?.cancel();
    _scroll.dispose();
    _tailScroll.dispose();
    super.dispose();
  }

  void _toggle() {
    setState(() {
      _open = !_open;
      if (_open) _everOpened = true;
    });
    _memo?.set(_memoKey, open: _open, userTouched: true);
    _sync();
    if (_open) _afterGrowth();
  }

  /// After the text grew: keep the tail line at its end, follow the bottom of
  /// the open box unless the user scrolled away, refresh the masks.
  void _afterGrowth() {
    SchedulerBinding.instance.addPostFrameCallback((_) {
      if (!mounted) return;
      if (_tailScroll.hasClients) {
        final pos = _tailScroll.position;
        final over = pos.maxScrollExtent > 1;
        if (over != _tailOverflows) setState(() => _tailOverflows = over);
        _tailScroll.jumpTo(pos.maxScrollExtent);
      }
      if (_scroll.hasClients) {
        if (_follow) _scroll.jumpTo(_scroll.position.maxScrollExtent);
        _updateMask();
      }
    });
  }

  void _updateMask() {
    if (!_scroll.hasClients) return;
    final p = _scroll.position;
    final max = (p.maxScrollExtent).clamp(0.0, double.infinity);
    final top = max > _maskThreshold && p.pixels > _maskThreshold;
    final bottom = max > _maskThreshold && p.pixels < max - _maskThreshold;
    if (top != _showTop || bottom != _showBottom) {
      setState(() {
        _showTop = top;
        _showBottom = bottom;
      });
    }
  }

  bool _onScroll(ScrollNotification n) {
    if (n.depth != 0 || n.metrics.axis != Axis.vertical) return false;
    // Only a user drag leaves the bottom; our own jumpTo lands at the bottom,
    // so the check is the same either way (reference handleScroll).
    final m = n.metrics;
    _follow = (m.maxScrollExtent - m.pixels) <= _bottomLock;
    _updateMask();
    return false;
  }

  int? _seconds() {
    final r = widget.row;
    if (r.streaming) {
      final start = _localStart;
      if (start == null) return null;
      final ms = DateTime.now().difference(start).inMilliseconds;
      return ms <= 0 ? 1 : (ms / 1000).ceil();
    }
    final d = r.durationMs;
    if (d == null) return null;
    return d <= 0 ? 1 : (d / 1000).ceil();
  }

  String _duration(PaneStrings s) {
    final secs = _seconds();
    if (secs == null) return s.t('thoughtFewSeconds');
    if (secs == 1) return s.t('thoughtOneSecond');
    return s.t('thoughtSeconds').replaceAll('{n}', '$secs');
  }

  @override
  Widget build(BuildContext context) {
    final r = widget.row;
    // Reference: a streaming reasoning row with no text yet renders nothing.
    if (r.streaming && r.text.isEmpty) return const SizedBox.shrink();
    final s = PaneStrings.of(context);
    final colors = context.colors;
    final sub = colors.foregroundSubtle;
    final tail = (r.streaming && !_open) ? thoughtTailLine(r.text) : null;
    final thinking = r.streaming && !_open;
    if (tail != null) _afterGrowth();

    final label = thinking
        ? _ShimmerLabel(
            key: const Key('thought-label-thinking'),
            text: s.t('thinking'),
            strong: colors.foreground,
            style: const TextStyle(fontSize: 14, fontWeight: FontWeight.w500),
          )
        : Row(mainAxisSize: MainAxisSize.min, children: [
            Text(s.t('thought'),
                style: TextStyle(
                    color: sub, fontSize: 14, fontWeight: FontWeight.w600)),
            const SizedBox(width: 8),
            // The duration must give way, not push the row past its box: at
            // x3.0 the english label ("Thought · 12 seconds") is wider than the
            // pane, and a bare Text there overflows the header Row by 122px.
            // The localized string length is what decides it, so the arabic
            // label fit while the english one did not - same layout, different
            // label width, which is why this only showed up in ltr.
            Flexible(
              child: Text('·  ${_duration(s)}',
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: TextStyle(color: sub, fontSize: 14)),
            ),
          ]);

    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      Semantics(
        button: true,
        expanded: _open,
        child: InkWell(
          key: const Key('thought-row'),
          onTap: _toggle,
          child: ConstrainedBox(
            constraints: const BoxConstraints(minHeight: 44),
            child: Row(children: [
              Icon(Icons.psychology_outlined, size: 16, color: sub),
              const SizedBox(width: 8),
              // The label keeps its width; only the tail shrinks.
              if (tail == null) Flexible(child: label) else label,
              if (tail != null) ...[
                const SizedBox(width: 8),
                Text('·', style: TextStyle(color: sub, fontSize: 14)),
                const SizedBox(width: 8),
                Expanded(child: _tailLine(tail, sub)),
              ],
            ]),
          ),
        ),
      ),
      if (_everOpened)
        Offstage(offstage: !_open, child: _content(r, colors, sub)),
    ]);
  }

  /// One line, no wrap, scrolled to its end so the newest words show and the
  /// older ones leave on the left. A 16px fade on both edges once it overflows.
  Widget _tailLine(String text, Color color) {
    final line = SingleChildScrollView(
      key: const Key('thought-tail'),
      controller: _tailScroll,
      scrollDirection: Axis.horizontal,
      physics: const NeverScrollableScrollPhysics(),
      child: Text(text,
          softWrap: false,
          maxLines: 1,
          textDirection: firstStrongDirection(text),
          style: TextStyle(color: color, fontSize: 14)),
    );
    if (!_tailOverflows) return line;
    return ShaderMask(
      blendMode: BlendMode.dstIn,
      shaderCallback: (b) {
        final e = (16 / (b.width <= 0 ? 1 : b.width)).clamp(0.0, 0.5);
        return LinearGradient(
          colors: const [
            Color(0x00000000),
            Color(0xFF000000),
            Color(0xFF000000),
            Color(0x00000000),
          ],
          stops: [0, e, 1 - e, 1],
        ).createShader(b);
      },
      child: line,
    );
  }

  Widget _content(ReasoningRow r, ReevColors colors, Color sub) {
    if (r.text.isEmpty) return const SizedBox.shrink();
    Widget box = ConstrainedBox(
      constraints: const BoxConstraints(maxHeight: kThoughtMaxHeight),
      child: NotificationListener<ScrollNotification>(
        onNotification: _onScroll,
        child: SingleChildScrollView(
          key: const Key('thought-scroll'),
          controller: _scroll,
          child: AutoDirText(r.text,
              style: TextStyle(color: sub, fontSize: 14, height: 1.5)),
        ),
      ),
    );
    if (_showTop || _showBottom) {
      box = ShaderMask(
        blendMode: BlendMode.dstIn,
        shaderCallback: (b) {
          final e = (kThoughtMaskEdge / (b.height <= 0 ? 1 : b.height))
              .clamp(0.0, 0.5);
          return LinearGradient(
            begin: Alignment.topCenter,
            end: Alignment.bottomCenter,
            colors: [
              _showTop ? const Color(0x00000000) : const Color(0xFF000000),
              const Color(0xFF000000),
              const Color(0xFF000000),
              _showBottom ? const Color(0x00000000) : const Color(0xFF000000),
            ],
            stops: [0, e, 1 - e, 1],
          ).createShader(b);
        },
        child: box,
      );
    }
    return Container(
      margin: const EdgeInsetsDirectional.only(start: 8, bottom: 8, top: 4),
      padding: const EdgeInsetsDirectional.only(start: 12),
      decoration: BoxDecoration(
          border: BorderDirectional(
              start: BorderSide(color: colors.border, width: 2))),
      child: box,
    );
  }
}

/// The reference `.animated-gradient-text`: the label's own gradient (strong,
/// strong to 34%, soft at 50%, strong from 66%) on a 300%-wide strip. Its
/// position runs 100% to 0% over the first half of the cycle and holds for the
/// second half, so a dip sweeps right to left once per cycle. 6s is the
/// phone-width cycle (styles.css, max-width 767px). Still text under reduced
/// motion. Only this label repaints.
class _ShimmerLabel extends StatefulWidget {
  const _ShimmerLabel(
      {super.key,
      required this.text,
      required this.strong,
      required this.style});
  final String text;
  final Color strong;
  final TextStyle style;
  @override
  State<_ShimmerLabel> createState() => _ShimmerLabelState();
}

class _ShimmerLabelState extends State<_ShimmerLabel>
    with SingleTickerProviderStateMixin {
  late final AnimationController _c =
      AnimationController(vsync: this, duration: const Duration(seconds: 6));
  bool _reduce = false;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _reduce = context.motion.reduceMotion;
    if (_reduce) {
      _c.stop();
      _c.value = 0;
    } else if (!_c.isAnimating) {
      _c.repeat();
    }
  }

  @override
  void dispose() {
    _c.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final text = Text(widget.text,
        maxLines: 1,
        softWrap: false,
        style: widget.style.copyWith(color: widget.strong));
    if (_reduce) return text;
    final soft = widget.strong.withValues(alpha: 0.2);
    return RepaintBoundary(
      child: AnimatedBuilder(
        animation: _c,
        builder: (context, child) {
          final t = _c.value;
          // x: 1 -> 0 over the first half, then 0.
          final x = t < 0.5 ? 1 - 2 * t : 0.0;
          return ShaderMask(
            blendMode: BlendMode.srcIn,
            shaderCallback: (b) {
              final w = b.width <= 0 ? 1.0 : b.width;
              // 300% strip; offset = -(strip - box) * position.
              final rect =
                  Rect.fromLTWH(b.left - 2 * w * x, b.top, 3 * w, b.height);
              return LinearGradient(
                colors: [
                  widget.strong,
                  widget.strong,
                  soft,
                  widget.strong,
                  widget.strong
                ],
                stops: const [0, 0.34, 0.5, 0.66, 1],
              ).createShader(rect);
            },
            child: child,
          );
        },
        child: text,
      ),
    );
  }
}
