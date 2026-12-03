import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../l10n/strings.dart';
import '../model/rows.dart';
import 'row_view.dart';

/// Reverse list so growth at the bottom never shifts scroll (perf report).
/// Stable keys + RepaintBoundary per row. Rows are given oldest-first; the
/// list reverses them internally.
class TimelineView extends StatefulWidget {
  const TimelineView({
    super.key,
    required this.rows,
    this.hasOlder = false,
    this.onLoadOlder,
    this.emptyLabel,
    this.padding = EdgeInsets.zero,
  });
  final EdgeInsets padding;
  final List<ConversationRow> rows;
  final bool hasOlder;
  final VoidCallback? onLoadOlder;
  final String? emptyLabel;
  @override
  State<TimelineView> createState() => _TimelineViewState();
}

class _TimelineViewState extends State<TimelineView> {
  /// Physical bound, not a heuristic: this many rows (>= ~24pt each) cannot
  /// fit any phone viewport, so skip the shrink-wrapped layout entirely.
  static const int _neverFitsRows = 60;

  /// Whether the content fits the viewport (measured after layout). While it
  /// fits the list is shrink-wrapped so it hugs the top; once it overflows the
  /// normal lazy reversed list takes over. Starts true (first frame measures).
  bool _fits = true;
  final _scroll = ScrollController();
  bool _atBottom = true;
  // Only the newest [_window] rows are mounted. A sliver list lays out every
  // row between index 0 and the target offset on a jump, so unbounded lists
  // freeze (3-5 s at 2000 rows). "Older" grows the window.
  static const _step = 150;
  int _window = _step;

  @override
  void initState() {
    super.initState();
    _scroll.addListener(() {
      final atBottom = _scroll.offset < 80;
      if (atBottom != _atBottom) {
        setState(() {
          _atBottom = atBottom;
          // Leaving the bottom: freeze the tail so rows that stream in below
          // never shift what the user is reading. Back at the bottom: thaw.
          _frozenLastId = atBottom || widget.rows.isEmpty ? null : widget.rows.last.id;
        });
      }
    });
  }

  /// Id of the newest row shown while the user reads history; newer rows wait
  /// until they return to the bottom (or send a message).
  String? _frozenLastId;
  List<ConversationRow>? _viewFor;
  String? _viewId;
  List<ConversationRow> _view = const [];

  List<ConversationRow> get _rows {
    final id = _frozenLastId;
    if (id == null) return widget.rows;
    if (identical(_viewFor, widget.rows) && _viewId == id) return _view;
    final i = widget.rows.lastIndexWhere((r) => r.id == id);
    _viewFor = widget.rows;
    _viewId = id;
    return _view = i < 0 ? widget.rows : widget.rows.sublist(0, i + 1);
  }

  @override
  void didUpdateWidget(TimelineView old) {
    super.didUpdateWidget(old);
    if (_frozenLastId == null || identical(old.rows, widget.rows)) return;
    // The user sent a message: show it.
    final oldIds = {for (final r in old.rows) r.id};
    final sent = widget.rows.any((r) => r is UserInputRow && !oldIds.contains(r.id));
    if (sent) {
      _frozenLastId = null;
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (_scroll.hasClients) _scroll.jumpTo(0);
      });
    }
  }

  @override
  void dispose() {
    _scroll.dispose();
    super.dispose();
  }

  // O(1) id lookup (was O(n) per call, O(n^2) per rebuild on long sessions).
  List<ConversationRow>? _idsFor;
  Map<String, int> _ids = const {};
  int? _indexById(String id) {
    if (!identical(_idsFor, _rows)) {
      _idsFor = _rows;
      _ids = {
        for (var i = 0; i < _rows.length; i++) _rows[i].id: i,
      };
    }
    return _ids[id];
  }

  /// Reverse list: offset 0 is the newest row, so this never touches
  /// maxScrollExtent. Far away: jump (cheap), near: animate.
  void _jumpLatest() {
    final vp = _scroll.position.viewportDimension;
    setState(() => _frozenLastId = null);
    if (_scroll.offset > vp * 3) {
      _scroll.jumpTo(0);
    } else {
      _scroll.animateTo(
        0,
        duration: const Duration(milliseconds: 200),
        curve: Curves.easeOut,
      );
    }
  }

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    if (_rows.isEmpty) {
      return Center(
        child: ReevEmptyState(
          icon: Icons.chat_bubble_outline,
          title: widget.emptyLabel ?? s.t('empty'),
        ),
      );
    }
    final total = _rows.length;
    final n = total < _window ? total : _window;
    final base = total - n; // rows[base..total) are mounted
    final hidden = base > 0;
    final extra = (hidden || widget.hasOlder) ? 1 : 0;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted || !_scroll.hasClients) return;
      final over = _scroll.position.maxScrollExtent > 0.5;
      if (over == _fits) setState(() => _fits = !over);
    });
    return Stack(
      children: [
        SelectionArea(
          child: ListView.builder(
            key: const Key('timeline'),
            controller: _scroll,
            reverse: true,
            // Short conversations start under the header (top-aligned, as in
            // the old app). A reversed list otherwise pins its few rows to
            // the composer. shrinkWrap sizes the list to its content (aligned
            // to the top of the Stack); _fits flips off once the measured
            // scroll extent shows an overflow.
            shrinkWrap: _fits && total <= _neverFitsRows,
            padding: widget.padding,
            itemCount: n + extra,
            findChildIndexCallback: (k) {
              if (k is ValueKey<String>) {
                final i = _indexById(k.value);
                return (i == null || i < base) ? null : n - 1 - (i - base);
              }
              return null;
            },
            itemBuilder: (c, i) {
              if (i >= n) {
                return SelectionContainer.disabled(
                  child: TextButton(
                    key: const Key('load-older'),
                    onPressed: () {
                      if (hidden) {
                        setState(() => _window += _step);
                      } else {
                        widget.onLoadOlder?.call();
                      }
                    },
                    child: Text(s.t('older')),
                  ),
                );
              }
              final row = _rows[total - 1 - i];
              return RepaintBoundary(
                key: ValueKey<String>(row.id),
                child: RowView(row),
              );
            },
          ),
        ),
        if (!_atBottom)
          Positioned(
            left: 0,
            right: 0,
            bottom: 8,
            child: Center(
              child: Semantics(
                button: true,
                label: s.t('jumpLatest'),
                child: ReevPressable(
                  key: const Key('jump-latest'),
                  onTap: _jumpLatest,
                  // 48dp touch target around the 32px circle
                  child: SizedBox(
                    width: 48,
                    height: 48,
                    child: Center(
                      child: DecoratedBox(
                        decoration: BoxDecoration(
                          shape: BoxShape.circle,
                          color: context.colors.card.withValues(alpha: 0.95),
                          border: Border.all(color: context.colors.border),
                        ),
                        child: SizedBox(
                          width: 32,
                          height: 32,
                          child: Icon(
                            Icons.arrow_downward,
                            size: 16,
                            color: context.colors.foreground,
                          ),
                        ),
                      ),
                    ),
                  ),
                ),
              ),
            ),
          ),
      ],
    );
  }
}
