import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../l10n/strings.dart';
import '../model/rows.dart';

/// Turn navigator (query map) for the conversation pane.
///
/// Port of the reference `v4/conversationTurnNavigatorHelpers.ts` +
/// `v4/ConversationTurnNavigator.tsx`: one bar per user query (only rows the
/// projection marks `realUser` - physical user rows also carry background,
/// goal and mailbox context, which are not queries), the query at the reading
/// position marked, tap to jump, press-and-hold for a preview of the query and
/// its answer.

/// Reference `CONVERSATION_TURN_NAVIGATOR_MIN_WIDTH_PX`: the rail appears only
/// when the conversation is at least this wide.
const double kTurnNavigatorMinWidthPx = 864;

const int _maxPreviewChars = 220;
const int _maxPreviewParagraphs = 2;

enum TurnPreviewKind { text, running, empty }

class TurnNavigatorItem {
  const TurnNavigatorItem({
    required this.rowId,
    required this.userPreview,
    required this.assistantPreview,
    required this.kind,
  });
  final String rowId;
  final String userPreview;
  final String assistantPreview;
  final TurnPreviewKind kind;
}

String _paragraphs(String text) {
  final parts = text
      .trim()
      .split(RegExp(r'\n\s*\n'))
      .map((p) => p.replaceAll(RegExp(r'\s+'), ' ').trim())
      .where((p) => p.isNotEmpty)
      .take(_maxPreviewParagraphs);
  return parts.join('\n');
}

String _truncate(String text) {
  if (text.length <= _maxPreviewChars) return text;
  return '${text.substring(0, _maxPreviewChars - 3).trimRight()}...';
}

String _preview(String text, String fallback) {
  final p = _paragraphs(text);
  return p.isEmpty ? fallback : _truncate(p);
}

/// Rail items from the pane rows (oldest first). The assistant preview is the
/// turn's text answer; a turn with no text shows the reference's "still
/// working" line while anything in it streams, otherwise "no text yet".
List<TurnNavigatorItem> buildTurnNavigatorItems(
  List<ConversationRow> rows,
  PaneStrings s,
) {
  final items = <TurnNavigatorItem>[];
  for (var i = 0; i < rows.length; i++) {
    final r = rows[i];
    if (r is! UserInputRow || !r.isRealUser) continue;
    final texts = <String>[];
    var running = false;
    for (var j = i + 1; j < rows.length; j++) {
      final n = rows[j];
      if (n is UserInputRow && n.isRealUser) break;
      if (n is AssistantTextRow) {
        if (n.markdown.trim().isNotEmpty) texts.add(n.markdown);
        if (n.streaming) running = true;
      } else if (n is ReasoningRow) {
        if (n.streaming) running = true;
      } else if (n is ToolCallRow) {
        if (n.running) running = true;
      }
    }
    final String assistantPreview;
    final TurnPreviewKind kind;
    if (texts.isNotEmpty) {
      assistantPreview = _truncate(_paragraphs(texts.join('\n\n')));
      kind = TurnPreviewKind.text;
    } else if (running) {
      assistantPreview = s.t('turnNavRunningAssistant');
      kind = TurnPreviewKind.running;
    } else {
      assistantPreview = s.t('turnNavEmptyAssistant');
      kind = TurnPreviewKind.empty;
    }
    items.add(TurnNavigatorItem(
      rowId: r.id,
      userPreview: _preview(r.text, s.t('turnNavUserFallback')),
      assistantPreview: assistantPreview,
      kind: kind,
    ));
  }
  return items;
}

/// Jumps the reversed timeline to a row. Rows are laid out lazily, so the
/// target is found by its own key: an evenly-spread first guess, then viewport
/// steps, then an exact reveal.
class TurnNavigatorJump {
  TurnNavigatorJump({
    required this.controller,
    required this.keysByRowId,
    required this.rowIds,
  });

  final ScrollController controller;
  final Map<String, GlobalKey> keysByRowId;

  /// Chronological (oldest first) row ids of the rail items.
  final List<String> rowIds;

  int? _nearestBuiltIndex(int targetIndex) {
    int? best;
    var bestDistance = 1 << 30;
    for (var i = 0; i < rowIds.length; i++) {
      if (keysByRowId[rowIds[i]]?.currentContext == null) continue;
      final d = (i - targetIndex).abs();
      if (d < bestDistance) {
        bestDistance = d;
        best = i;
      }
    }
    return best;
  }

  Future<void> jumpTo(String rowId) async {
    final targetIndex = rowIds.indexOf(rowId);
    if (targetIndex < 0) return;
    final key = keysByRowId.putIfAbsent(
        rowId, () => GlobalKey(debugLabel: 'turn-$rowId'));
    if (!controller.hasClients) return;
    if (key.currentContext == null) {
      final p = controller.position;
      final last = rowIds.length - 1;
      final share = last <= 0 ? 1.0 : 1 - (targetIndex / last);
      final guess = (p.maxScrollExtent * share).clamp(0.0, p.maxScrollExtent);
      if ((guess - p.pixels).abs() > 1) {
        controller.jumpTo(guess);
        await WidgetsBinding.instance.endOfFrame;
      }
    }
    var guard = 0;
    while (key.currentContext == null && guard++ < 60) {
      final p = controller.position;
      final near = _nearestBuiltIndex(targetIndex);
      // Older rows sit at larger scroll offsets (reversed list).
      final older = near == null || targetIndex < near;
      final next = (p.pixels + (older ? 1 : -1) * p.viewportDimension * 0.6)
          .clamp(0.0, p.maxScrollExtent);
      if ((next - p.pixels).abs() < 1) break;
      controller.jumpTo(next);
      await WidgetsBinding.instance.endOfFrame;
    }
    final ctx = key.currentContext;
    if (ctx != null && ctx.mounted) {
      await Scrollable.ensureVisible(
        ctx,
        alignment: 0.05,
        duration: const Duration(milliseconds: 220),
        curve: Curves.easeOut,
      );
    }
  }
}

/// Index of the query at the reading position: the last query whose top has
/// passed the upper third of the viewport. Measured from the rows that are
/// actually laid out, so no estimated heights are involved.
int resolveActiveTurnIndex({
  required List<String> rowIds,
  required Map<String, GlobalKey> keysByRowId,
  required RenderBox viewport,
  required double thresholdY,
}) {
  var active = -1;
  for (var i = 0; i < rowIds.length; i++) {
    final ctx = keysByRowId[rowIds[i]]?.currentContext;
    if (ctx == null) continue;
    final box = ctx.findRenderObject();
    if (box is! RenderBox || !box.hasSize) continue;
    final dy = box.localToGlobal(Offset.zero, ancestor: viewport).dy;
    if (dy <= thresholdY) active = i;
  }
  if (active >= 0) return active;
  for (var i = 0; i < rowIds.length; i++) {
    final ctx = keysByRowId[rowIds[i]]?.currentContext;
    if (ctx == null) continue;
    final box = ctx.findRenderObject();
    if (box is RenderBox && box.hasSize) return i;
  }
  return 0;
}

/// The rail: 48 wide, bars 12x2, centred vertically, scrollable when there are
/// more queries than fit. Hidden below the reference's width gate and when
/// there is nothing to navigate (fewer than two queries).
class TurnNavigatorRail extends StatelessWidget {
  const TurnNavigatorRail({
    super.key,
    required this.items,
    required this.activeIndex,
    required this.width,
    required this.strings,
    required this.onJump,
    this.onPreview,
  });

  final List<TurnNavigatorItem> items;
  final int activeIndex;
  final double width;
  final PaneStrings strings;
  final void Function(TurnNavigatorItem item) onJump;
  final void Function(TurnNavigatorItem item, BuildContext context)? onPreview;

  static const double itemHeight = 12;

  /// Gutter reserved for the rail (the bar starts at 12 and the active bar is
  /// 18 wide, so 48 keeps every bar clear of the content column).
  static const double gutterWidth = 48;

  @override
  Widget build(BuildContext context) {
    if (width < kTurnNavigatorMinWidthPx || items.length < 2) {
      return const SizedBox.shrink();
    }
    final colors = context.colors;
    return Semantics(
      container: true,
      label: strings.t('turnNavLabel'),
      child: SizedBox(
        key: const ValueKey('turn-nav-rail'),
        width: 48,
        child: LayoutBuilder(
          builder: (c, box) {
            final maxHeight =
                box.maxHeight.isFinite ? box.maxHeight - 96 : double.infinity;
            return Align(
              alignment: AlignmentDirectional.centerStart,
              child: ConstrainedBox(
                constraints: BoxConstraints(
                    maxHeight: maxHeight.isFinite && maxHeight > 0
                        ? maxHeight
                        : double.infinity),
                child: ListView.builder(
                  key: const ValueKey('turn-nav-list'),
                  shrinkWrap: true,
                  padding: const EdgeInsetsDirectional.only(start: 12),
                  itemExtent: itemHeight,
                  itemCount: items.length,
                  itemBuilder: (c, i) {
                    final item = items[i];
                    final active = i == activeIndex;
                    return Semantics(
                      button: true,
                      selected: active,
                      label: strings
                          .tf('turnNavJumpToQuery', {'index': '${i + 1}'}),
                      child: GestureDetector(
                        key: ValueKey('turn-nav-item-$i'),
                        behavior: HitTestBehavior.opaque,
                        onTap: () => onJump(item),
                        onLongPress: onPreview == null
                            ? null
                            : () => onPreview!(item, c),
                        child: SizedBox(
                          height: itemHeight,
                          width: 48,
                          child: Align(
                            alignment: AlignmentDirectional.centerStart,
                            child: AnimatedContainer(
                              duration: const Duration(milliseconds: 150),
                              curve: Curves.easeOut,
                              width: active ? 18 : 12,
                              height: active ? 3 : 2,
                              decoration: BoxDecoration(
                                color: active
                                    ? colors.foreground.withValues(alpha: 0.9)
                                    : colors.foregroundSubtlest,
                                borderRadius: BorderRadius.circular(999),
                              ),
                            ),
                          ),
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
