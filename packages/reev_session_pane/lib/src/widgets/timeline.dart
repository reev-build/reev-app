import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/foundation.dart'
    show ValueListenable, visibleForTesting;
import 'package:flutter/rendering.dart' show SelectedContent;
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'package:reev_timeline_rows/reev_timeline_rows.dart'
    show ReevOpeningIndicator;

import '../l10n/strings.dart';
import '../logic/conversation_selection.dart';
import '../model/rows.dart';
import 'conversation_selection_menu.dart';
import 'group_open_memo.dart';
import 'row_view.dart';
import 'timeline_scroll_memory.dart';

import 'turn_navigator.dart';

/// How close to the top of the loaded history a page starts loading.
///
/// The reference fetches early rather than when the reader arrives: its trigger
/// is the larger of 64px and two viewport heights
/// (packages/ui/src/v4/timelineScrollAnchor.ts:277-300 - LOAD_OLDER_TRIGGER_PX
/// = 64, LOAD_OLDER_PREFETCH_VIEWPORTS = 2, historyPrefetchTriggerPx). Ours
/// waited for 24px from the very top, so the list stalled at the boundary and
/// the "Load older" button was what the reader met. Two viewports of lead time
/// is enough for the fetch and the layout to finish before the reader arrives.
const double kLoadOlderTriggerPx = 64;
const double kLoadOlderPrefetchViewports = 2;

/// The reference's rule, ported: the larger of [kLoadOlderTriggerPx] and
/// [kLoadOlderPrefetchViewports] viewport heights, with an unmeasured or
/// nonsense viewport falling back to the flat 64px.
double historyPrefetchTriggerPx(double viewportHeight) {
  if (!viewportHeight.isFinite || viewportHeight <= 0) {
    return kLoadOlderTriggerPx;
  }
  final prefetch = viewportHeight * kLoadOlderPrefetchViewports;
  return prefetch > kLoadOlderTriggerPx ? prefetch : kLoadOlderTriggerPx;
}

/// Whether the scroll position is inside the prefetch window. The list is
/// reversed, so the top of the history is [maxScrollExtent] and this asks how
/// much is left above rather than how far down we are.
bool shouldLoadOlderAt({
  required double pixels,
  required double maxScrollExtent,
  required double viewportHeight,
}) {
  if (maxScrollExtent <= 0) return false;
  return pixels >= maxScrollExtent - historyPrefetchTriggerPx(viewportHeight);
}

/// The seam a host passes to let a passage in the transcript be quoted into
/// the draft it owns. Mirrors the reference's `selectionActions` prop: the
/// timeline decides what is eligible and hands over one reference, and the host
/// decides where it lands.
class TimelineSelectionActions {
  const TimelineSelectionActions({
    required this.sessionId,
    required this.onAdd,
    this.enabled = true,
  });

  /// Session the selection came from, carried on the reference so a draft that
  /// outlives a session switch still says where the passage was read.
  final String sessionId;

  /// Adds one eligible selection. Called once per action, never for a refused
  /// selection.
  final void Function(ConversationSelectionReference reference) onAdd;

  /// The reference's `enabled` input to the guard: a host can keep the action
  /// off (for example while the draft is read-only) without unmounting it.
  final bool enabled;
}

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
    this.emptyState,
    this.opening = false,
    this.padding = EdgeInsets.zero,
    this.revealRow,
    this.trailing,
    this.running = false,
    this.memoryKey,
    this.scrollMemory,
    this.selectionActions,
  });

  /// Ask the list to scroll a row into view. Find sets this to the active
  /// match's row; the request is read once per change, never polled.
  final ValueListenable<String?>? revealRow;

  /// Drawn at the end of the transcript, in the list flow: the turn's own tail
  /// slot. The reference puts the retry notice here, in place of the working
  /// indicator (ConversationTurnGroup.tsx:208-240 @82a618d4), so it scrolls
  /// with the conversation instead of hovering above the composer.
  final Widget? trailing;

  /// Whether a turn is running. The reference rings the jump-to-latest button
  /// while one is: a 1px conic gradient sweeping once a second around the
  /// circle, the arrow itself still (ConversationTimeline.tsx:157-183
  /// @82a618d4). Under motion-reduce it is a static ring, which is also what
  /// our animation-disabled goldens capture.
  final bool running;

  /// Identity of the session this timeline shows. With a key, leaving a session
  /// and coming back restores the reading position instead of pinning to the
  /// newest row (reference ConversationTimeline.tsx:1379-1404 @82a618d4). Null
  /// disables the memory: the list always opens on the newest row.
  final String? memoryKey;

  /// Store the positions live in; defaults to [TimelineScrollMemory.shared].
  final TimelineScrollMemory? scrollMemory;

  /// What a selection in the transcript can be turned into. Null leaves the
  /// platform's own selection menu in place, which is what a host that has no
  /// draft to add to wants (the reference does the same: the tooltip is mounted
  /// only when `selectionActions` is passed,
  /// v4/ConversationTimeline.tsx:2004-2013 @ REEV archive 2026-12-01 (copy
  /// c7735821, 26,141 files)).
  final TimelineSelectionActions? selectionActions;

  final EdgeInsets padding;
  final List<ConversationRow> rows;
  final bool hasOlder;
  final VoidCallback? onLoadOlder;
  final String? emptyLabel;

  /// Shown above the empty label when there is nothing to read yet - the
  /// session draft's suggested prompts (reference
  /// ConversationDraftSuggestedPrompts sits in the draft, not in the composer
  /// slot).
  final Widget? emptyState;

  /// A session that is being opened, or reconnected to, with nothing to read
  /// yet. The reference draws its opening indicator in this slot instead of the
  /// empty block (ConversationTimeline mounts ConversationOpeningIndicator),
  /// rotating its own lines - so this replaces the empty content rather than
  /// sitting above it, and the widget owns its timer.
  final bool opening;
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

  /// Last measured viewport height, so a height change (a panel or a banner
  /// appearing) can be compensated instead of shifting what the user reads.
  // Only the newest [_window] rows are mounted. A sliver list lays out every
  // row between index 0 and the target offset on a jump, so unbounded lists
  // freeze (3-5 s at 2000 rows). "Older" grows the window.
  static const _step = 150;
  int _window = _step;

  // Turn navigator (query map): keys per mounted row, the query at the reading
  // position, and a memoised item list.
  final _rowKeys = <String, GlobalKey>{};

  /// Plain text of the live selection, from the SelectionArea's own callback.
  /// Flutter's [SelectedContent] carries only text, so the row a selection came
  /// from is resolved from the selection's anchors instead.
  String? _selectedText;

  /// A GlobalKey is only useful while its row exists. Entries are added for
  /// every row ever laid out and were never removed, so a long session kept one
  /// per row it had ever shown. Called when the row list changes. The O(rows)
  /// scan runs only when a row can have left the list: there are more keys than
  /// rows, or the first row is no longer the same one (the window slid or the
  /// list was replaced). A streaming delta changes neither, so it never scans.
  /// Rows that left from the middle or the end without either sign are not
  /// caught until one of them happens; that is the known limit.
  @visibleForTesting
  int get debugRowKeyCount => _rowKeys.length;

  void _pruneRowKeys(List<ConversationRow> previous) {
    final rows = widget.rows;
    final slid = previous.isNotEmpty &&
        rows.isNotEmpty &&
        previous.first.id != rows.first.id;
    if (!slid && _rowKeys.length <= rows.length) return;
    final live = {for (final r in rows) r.id};
    _rowKeys.removeWhere((id, _) => !live.contains(id));
  }

  /// Open state of the turn groups; outlives rows the lazy list disposes.
  final _groupMemo = GroupOpenStore();
  final _viewportKey = GlobalKey();
  int _active = 0;
  bool _activeQueued = false;
  List<ConversationRow>? _itemsFor;
  List<TurnNavigatorItem> _items = const [];

  @override
  void initState() {
    super.initState();
    widget.revealRow?.addListener(_onRevealRequest);
    _scroll.addListener(_scheduleActive);
    _scroll.addListener(_maybeAutoLoadOlder);
    _scroll.addListener(_rememberScroll);
    _scroll.addListener(() {
      final atBottom = _scroll.offset < 80;
      if (atBottom != _atBottom) {
        setState(() {
          _atBottom = atBottom;
          // Leaving the bottom: freeze the tail so rows that stream in below
          // never shift what the user is reading. Back at the bottom: thaw.
          _frozenLastId =
              atBottom || widget.rows.isEmpty ? null : widget.rows.last.id;
        });
      }
    });
    _restoreScrollMemory(widget.memoryKey);
  }

  /// Per-session reading position (reference `chatSessionScrollMemory.ts`
  /// @82a618d4): the offset is kept while the user is away from the bottom and
  /// forgotten as soon as they are back at it, so a session they were following
  /// still opens on the newest row.
  TimelineScrollMemory get _memory =>
      widget.scrollMemory ?? TimelineScrollMemory.shared;

  void _rememberScroll() {
    final key = widget.memoryKey;
    if (key == null || !_scroll.hasClients) return;
    if (_scroll.offset < 80) {
      _memory.forget(key);
    } else {
      _memory.save(key, _scroll.offset);
    }
  }

  /// Restore [key]: its remembered offset, or the bottom when the session has
  /// none. Runs after a frame and retries a few frames while the list still
  /// reports no scroll range, because the first frame has not measured the rows
  /// yet. The reference waits the same way (`waitFor: "rows" | "content"`).
  void _restoreScrollMemory(String? key, {int attempts = 6}) {
    if (key == null) return;
    final saved = _memory.offsetFor(key);
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) return;
      if (!_scroll.hasClients) {
        // No list yet (an empty transcript draws the empty state, not the
        // list). Keep waiting for the rows the same way we wait for the
        // extent; the reference waits on `rows` for exactly this reason.
        if (attempts > 1) _restoreScrollMemory(key, attempts: attempts - 1);
        return;
      }
      final p = _scroll.position;
      if (saved == null) {
        // No memory for this session: newest row, as before.
        if (p.pixels > 0.5) _scroll.jumpTo(0);
        if (_frozenLastId != null) setState(() => _frozenLastId = null);
        return;
      }
      if (p.maxScrollExtent <= 0) {
        if (attempts > 1) _restoreScrollMemory(key, attempts: attempts - 1);
        return;
      }
      final target = saved.clamp(0.0, p.maxScrollExtent);
      if ((target - p.pixels).abs() > 0.5) _scroll.jumpTo(target);
      final atBottom = target < 80;
      final freeze =
          atBottom || widget.rows.isEmpty ? null : widget.rows.last.id;
      if (atBottom != _atBottom || freeze != _frozenLastId) {
        setState(() {
          _atBottom = atBottom;
          _frozenLastId = freeze;
        });
      }
    });
  }

  /// Id of the newest row shown while the user reads history; newer rows wait
  /// until they return to the bottom (or send a message).
  /// Window size and list viewport height at the last frame. A window resize
  /// (rotation) changes the viewport height, and because this list is
  /// `reverse: true` the offset is measured from the bottom end: everything
  /// moves up by the delta and the row being read walks off the top of the
  /// screen. A panel taking height above the list changes the viewport height
  /// too, and must NOT be compensated - the anchoring already holds the line
  /// there (see the note above the ListView.builder) - which is why the
  /// trigger is the window size and not the viewport. Content-extent changes
  /// never move the window, so they never compensate.
  Size? _lastWindow;
  double? _lastViewportH;

  /// Holds the reading position across a window resize: Ahmed's ruling on
  /// rotation is that the row the user is reading keeps its place relative to
  /// the top of the viewport, in both directions. Pinned at the newest row
  /// (offset 0) the anchoring is already right and scrolling here would drag
  /// the reader off the bottom end, so that case returns early.
  void _compensateWindowResize(Size window) {
    if (!mounted || !_scroll.hasClients) return;
    final p = _scroll.position;
    final h = p.viewportDimension;
    final lastWindow = _lastWindow;
    final lastH = _lastViewportH;
    _lastWindow = window;
    _lastViewportH = h;
    if (lastWindow == null || lastH == null || lastWindow == window) return;
    if (p.pixels <= 0.5) return;
    final delta = lastH - h;
    if (delta.abs() < 0.5) return;
    final target = (p.pixels + delta).clamp(0.0, p.maxScrollExtent);
    if ((target - p.pixels).abs() > 0.5) _scroll.jumpTo(target);
  }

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
    if (!identical(old.rows, widget.rows)) _pruneRowKeys(old.rows);
    if (old.memoryKey != widget.memoryKey) {
      _restoreScrollMemory(widget.memoryKey);
    }
    if (_frozenLastId == null || identical(old.rows, widget.rows)) return;
    // The user sent a message: show it.
    final oldIds = {for (final r in old.rows) r.id};
    final sent =
        widget.rows.any((r) => r is UserInputRow && !oldIds.contains(r.id));
    if (sent) {
      _frozenLastId = null;
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (_scroll.hasClients) _scroll.jumpTo(0);
      });
    }
  }

  void _scheduleActive() {
    if (_activeQueued) return;
    _activeQueued = true;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      _activeQueued = false;
      _recomputeActive();
    });
  }

  void _recomputeActive() {
    if (!mounted || _items.length < 2) return;
    final vp = _viewportKey.currentContext?.findRenderObject();
    if (vp is! RenderBox || !vp.hasSize) return;
    final idx = resolveActiveTurnIndex(
      rowIds: [for (final i in _items) i.rowId],
      keysByRowId: _rowKeys,
      viewport: vp,
      thresholdY: vp.size.height * 0.33,
    );
    if (idx != _active) setState(() => _active = idx);
  }

  List<TurnNavigatorItem> _railItems(PaneStrings s) {
    final rows = _rows;
    if (identical(_itemsFor, rows)) return _items;
    _itemsFor = rows;
    return _items = buildTurnNavigatorItems(rows, s);
  }

  /// Grows the mounted window so an older query can be jumped to, then scrolls
  /// to it. Rows older than the loaded window are not reachable from the rail
  /// (they are not loaded yet).
  Future<void> _jumpToTurn(String rowId) async {
    final idx = _indexById(rowId);
    if (idx == null) return;
    final total = _rows.length;
    final needed = total - idx + 8;
    if (needed > _window) {
      setState(() {
        _window = needed;
        _frozenLastId = null;
      });
      await WidgetsBinding.instance.endOfFrame;
      if (!mounted) return;
    }
    await TurnNavigatorJump(
      controller: _scroll,
      keysByRowId: _rowKeys,
      rowIds: [for (final i in _items) i.rowId],
    ).jumpTo(rowId);
    _recomputeActive();
  }

  void _onRevealRequest() {
    final id = widget.revealRow?.value;
    if (id != null) unawaited(_reveal(id));
  }

  /// Reveals any row, not just a turn: grows the mounted window until the row
  /// exists, then uses the same jump the turn rail uses. A row older than the
  /// loaded window is not reachable until "older" has been loaded, so this
  /// returns quietly instead of guessing an offset.
  Future<void> _reveal(String rowId) async {
    final idx = _indexById(rowId);
    if (idx == null) return;
    final needed = _rows.length - idx + 8;
    if (needed > _window) {
      setState(() {
        _window = needed;
        _frozenLastId = null;
      });
      await WidgetsBinding.instance.endOfFrame;
      if (!mounted) return;
    }
    await TurnNavigatorJump(
      controller: _scroll,
      keysByRowId: _rowKeys,
      rowIds: [for (final r in _rows) r.id],
    ).jumpTo(rowId);
  }

  void _showTurnPreview(TurnNavigatorItem item, BuildContext railContext) {
    final colors = railContext.colors;
    showDialog<void>(
      context: railContext,
      barrierColor: Colors.transparent,
      builder: (c) => Align(
        alignment: AlignmentDirectional.centerStart,
        child: Padding(
          padding: const EdgeInsetsDirectional.only(start: 64),
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 320),
            child: Material(
              color: colors.card,
              elevation: 8,
              borderRadius: BorderRadius.circular(12),
              child: Padding(
                padding: const EdgeInsets.all(12),
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(item.userPreview,
                        maxLines: 2,
                        overflow: TextOverflow.ellipsis,
                        style: TextStyle(
                            fontWeight: FontWeight.w500,
                            fontSize: 14,
                            color: colors.foreground)),
                    const SizedBox(height: 8),
                    Text(item.assistantPreview,
                        maxLines: 3,
                        overflow: TextOverflow.ellipsis,
                        style: TextStyle(
                          fontSize: 14,
                          color: item.kind == TurnPreviewKind.text
                              ? colors.foreground.withValues(alpha: 0.8)
                              : colors.foregroundSubtle,
                        )),
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }

  @override
  void dispose() {
    widget.revealRow?.removeListener(_onRevealRequest);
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

  /// Paging at the top of the history (reference: ConversationTimeline calls
  /// loadOlder from its scroll handler). Growing the mounted window is local
  /// and instant; fetching an older page asks the host. Reversed list, so
  /// reaching the top is offset == maxScrollExtent and prepended rows never
  /// shift what is being read.
  bool _autoLoading = false;
  void _maybeAutoLoadOlder() {
    if (_autoLoading || !mounted) return;
    if (!_scroll.hasClients) return;
    final p = _scroll.position;
    if (!shouldLoadOlderAt(
      pixels: p.pixels,
      maxScrollExtent: p.maxScrollExtent,
      viewportHeight: p.viewportDimension,
    )) {
      return;
    }
    final total = _rows.length;
    final base = total - (total < _window ? total : _window);
    if (base > 0) {
      _autoLoading = true;
      setState(() => _window += _step);
      WidgetsBinding.instance.addPostFrameCallback((_) => _autoLoading = false);
      return;
    }
    if (!widget.hasOlder || widget.onLoadOlder == null) return;
    _autoLoading = true;
    Future.sync(() => widget.onLoadOlder!()).whenComplete(() {
      _autoLoading = false;
    });
  }

  void _onSelectionChanged(SelectedContent? content) {
    _selectedText = content?.plainText;
  }

  /// The row both ends of the selection sit in, or null when the selection
  /// spans rows or falls outside them. The reference compares the two DOM
  /// nodes (`startRow === endRow`, ConversationSelectionTooltip.tsx:87-98); the
  /// anchors are what Flutter exposes, so the same question is asked by
  /// hit-testing them against the rows the list has laid out.
  ConversationRow? _rowUnderSelection(TextSelectionToolbarAnchors anchors) {
    final start = _rowAtPoint(anchors.primaryAnchor);
    if (start == null) return null;
    final secondary = anchors.secondaryAnchor;
    if (secondary == null) return start;
    final end = _rowAtPoint(secondary);
    return identical(start, end) ? start : null;
  }

  ConversationRow? _rowAtPoint(Offset global) {
    for (final row in _rows) {
      final box = _rowKeys[row.id]?.currentContext?.findRenderObject();
      if (box is! RenderBox || !box.attached || !box.hasSize) continue;
      final rect = box.localToGlobal(Offset.zero) & box.size;
      if (rect.contains(global)) return row;
    }
    return null;
  }

  /// The reference's selection menu, or the platform's own when the guard
  /// refuses the passage: copy and select-all stay reachable either way.
  Widget _selectionMenu(BuildContext context, SelectableRegionState state) {
    if (widget.selectionActions == null) {
      return AdaptiveTextSelectionToolbar.selectableRegion(
        selectableRegionState: state,
      );
    }
    final s = PaneStrings.of(context);
    final anchors = state.contextMenuAnchors;
    final text = (_selectedText ?? '').trim();
    final row = _rowUnderSelection(anchors);
    final contentType = row == null ? null : selectionContentTypeFor(row);
    final guard = conversationSelectionGuard(
      enabled: widget.selectionActions?.enabled ?? false,
      sameRow: row != null,
      insideTimeline: row != null,
      // Rows carry no selectable controls, so no endpoint can land inside one.
      excludedEndpoint: false,
      // One SelectionArea holds the whole transcript: a selection always shares
      // its registrar.
      sameSelectableRegion: true,
      supportedContent: contentType != null,
      text: text,
      hasLayout: anchors.primaryAnchor != Offset.zero,
    );
    if (guard == ConversationSelectionGuardResult.ineligible) {
      return AdaptiveTextSelectionToolbar.selectableRegion(
        selectableRegionState: state,
      );
    }
    if (guard == ConversationSelectionGuardResult.singleLimit) {
      return ConversationSelectionMenu(limitLine: s.t('selectionLimitSingle'));
    }
    return ConversationSelectionMenu(
      actionLabel: s.t('selectionAddToChat'),
      onAction: () {
        final host = widget.selectionActions;
        final target = _rowUnderSelection(anchors);
        final kind = target == null ? null : selectionContentTypeFor(target);
        if (host == null || target == null || kind == null) return;
        state.hideToolbar();
        host.onAdd(
          ConversationSelectionReference(
            id: newConversationSelectionId(),
            sourceSessionId: host.sessionId,
            sourceRowId: target.id,
            contentType: kind,
            text: text,
          ),
        );
      },
    );
  }

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    if (_rows.isEmpty) {
      final label = ReevEmptyState(
        icon: Icons.chat_bubble_outline,
        title: widget.emptyLabel ?? s.t('empty'),
      );
      Widget content = widget.emptyState == null
          ? label
          : Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                widget.emptyState!,
                const SizedBox(height: 16),
                label,
              ],
            );
      // An opening session replaces the block rather than sitting above it: the
      // indicator is the whole of what there is to read.
      if (widget.opening) content = const ReevOpeningIndicator();
      // A retry can be the only thing there is to show (the turn's rows have
      // not arrived yet): the tail slot still draws, under the empty state.
      final withTail = widget.trailing == null
          ? content
          : Column(mainAxisSize: MainAxisSize.min, children: [
              content,
              const SizedBox(height: 8),
              widget.trailing!,
            ]);
      // The pane can hand this slot a viewport shorter than the empty state:
      // with the keyboard up in landscape the transcript gets 0 to 18px while
      // the composer keeps its own line, and a Center around a fixed Column
      // overflows there (measured 71px at 0, 21px at 18.6) - the striped
      // overflow a user sees after rotating with the keyboard up. Scroll
      // instead: centred while it fits, scrollable when it does not, and never
      // painting outside the slot.
      return LayoutBuilder(
        builder: (ctx, cons) => SingleChildScrollView(
          child: ConstrainedBox(
            constraints: BoxConstraints(
                minHeight: cons.hasBoundedHeight ? cons.maxHeight : 0),
            child: Center(child: withTail),
          ),
        ),
      );
    }
    final total = _rows.length;
    final n = total < _window ? total : _window;
    final base = total - n; // rows[base..total) are mounted
    final hidden = base > 0;
    final extra = (hidden || widget.hasOlder) ? 1 : 0;
    // One more item when the pane hands the list a tail slot.
    final tail = widget.trailing == null ? 0 : 1;
    final window = MediaQuery.sizeOf(context);
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted || !_scroll.hasClients) return;
      _compensateWindowResize(window);
      final over = _scroll.position.maxScrollExtent > 0.5;
      if (over == _fits) setState(() => _fits = !over);
    });
    final navItems = _railItems(s);
    WidgetsBinding.instance.addPostFrameCallback((_) => _scheduleActive());
    return LayoutBuilder(builder: (ctx, constraints) {
      // No scroll compensation for a height change here: this list is
      // `reverse: true`, so its content is anchored at the bottom end and the
      // reading line already holds when a panel or banner appears above it
      // (measured: a 92px status panel leaves the line where it was). Jumping
      // the offset by the height delta on top of that moved the line by the
      // full delta - the old code did exactly that, unnoticed because the
      // panel used to render nothing in that state.
      // The rail lives in its own gutter: when it is shown the content column
      // is inset by its width so no bar can ever draw over a message.
      final railVisible = navItems.length >= 2 &&
          constraints.maxWidth >= kTurnNavigatorMinWidthPx;
      final gutter = railVisible ? TurnNavigatorRail.gutterWidth : 0.0;
      final rtl = Directionality.of(ctx) == TextDirection.rtl;
      final listPadding = EdgeInsets.fromLTRB(
        widget.padding.left + (rtl ? 0 : gutter),
        widget.padding.top,
        widget.padding.right + (rtl ? gutter : 0),
        widget.padding.bottom,
      );
      return GroupOpenMemo(
        memo: _groupMemo,
        child: Stack(
          children: [
            SelectionArea(
              onSelectionChanged: _onSelectionChanged,
              // Always a builder: a null one crashes the SDK's toolbar path
              // (selectable_region.dart:1396 null-checks it). With no host
              // action the builder returns the platform menu itself.
              contextMenuBuilder: _selectionMenu,
              child: KeyedSubtree(
                key: const Key('timeline'),
                child: ListView.builder(
                  key: _viewportKey,
                  controller: _scroll,
                  reverse: true,
                  // Short conversations start under the header (top-aligned, as in
                  // the old app). A reversed list otherwise pins its few rows to
                  // the composer. shrinkWrap sizes the list to its content (aligned
                  // to the top of the Stack); _fits flips off once the measured
                  // scroll extent shows an overflow.
                  shrinkWrap: _fits && total <= _neverFitsRows,
                  padding: listPadding,
                  itemCount: n + extra + tail,
                  findChildIndexCallback: (k) {
                    if (k is ValueKey<String>) {
                      final i = _indexById(k.value);
                      return (i == null || i < base)
                          ? null
                          : tail + n - 1 - (i - base);
                    }
                    return null;
                  },
                  itemBuilder: (c, i) {
                    if (tail == 1 && i == 0) return widget.trailing!;
                    i -= tail;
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
                    // Every row gets a rail key, not just user queries: a find match
                    // is usually assistant text, and a reveal can only scroll to a
                    // row that has a context. The rail looks keys up by its own item
                    // ids, so the extra entries are never read there.
                    return RepaintBoundary(
                      key: ValueKey<String>(row.id),
                      child: KeyedSubtree(
                        key: _rowKeys.putIfAbsent(row.id,
                            () => GlobalKey(debugLabel: 'turn-${row.id}')),
                        child: RowView(row),
                      ),
                    );
                  },
                ),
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
                              color:
                                  context.colors.card.withValues(alpha: 0.95),
                              border: Border.all(color: context.colors.border),
                            ),
                            child: SizedBox(
                              width: 32,
                              height: 32,
                              child: Stack(
                                alignment: Alignment.center,
                                children: [
                                  if (widget.running)
                                    const Positioned.fill(
                                        child: _JumpRing()),
                                  Icon(
                                    Icons.arrow_downward,
                                    size: 16,
                                    color: context.colors.foreground,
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
            if (navItems.length >= 2)
              PositionedDirectional(
                start: 0,
                top: 0,
                bottom: 0,
                child: TurnNavigatorRail(
                  items: navItems,
                  activeIndex: _active.clamp(
                      0, navItems.isEmpty ? 0 : navItems.length - 1),
                  width: constraints.maxWidth,
                  strings: s,
                  onJump: (item) => _jumpToTurn(item.rowId),
                  onPreview: _showTurnPreview,
                ),
              ),
          ],
        ),
      );
    });
  }
}

/// The live-turn ring on the jump button: a 1px conic gradient that sweeps
/// once a second while a turn runs (ConversationTimeline.tsx:157-183
/// @82a618d4). It paints nothing else and takes no hits; the arrow under it
/// never moves.
class _JumpRing extends StatefulWidget {
  const _JumpRing();

  @override
  State<_JumpRing> createState() => _JumpRingState();
}

class _JumpRingState extends State<_JumpRing>
    with SingleTickerProviderStateMixin {
  late final AnimationController _c =
      AnimationController(vsync: this, duration: const Duration(seconds: 1));

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    // motion-reduce in the reference: the ring holds still.
    if (MediaQuery.maybeDisableAnimationsOf(context) ?? false) {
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
  Widget build(BuildContext context) => IgnorePointer(
        child: AnimatedBuilder(
          animation: _c,
          builder: (context, _) => CustomPaint(
            key: const Key('jump-latest-ring'),
            painter: _JumpRingPainter(
                progress: _c.value, color: context.colors.resizeHandle),
          ),
        ),
      );
}

class _JumpRingPainter extends CustomPainter {
  const _JumpRingPainter({required this.progress, required this.color});

  final double progress;
  final Color color;

  @override
  void paint(Canvas canvas, Size size) {
    final rect = Offset.zero & size;
    final paint = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = 1
      ..shader = SweepGradient(
        colors: [color.withValues(alpha: 0), color],
        stops: const [0.25, 1.0],
        transform: GradientRotation(progress * 2 * math.pi),
      ).createShader(rect);
    canvas.drawCircle(rect.center, rect.shortestSide / 2 - 0.5, paint);
  }

  @override
  bool shouldRepaint(_JumpRingPainter old) =>
      old.progress != progress || old.color != color;
}
