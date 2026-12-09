/// The reply's hook details, ported from the reference
/// (ConversationHookDetailsAction, ConversationRowView.tsx:1547-1550).
///
/// A button in the action bar opening a popover that lists every hook that
/// actually ran in the turn: event name, where the hook came from, how long it
/// took, and what happened to it. The reference draws no hook row in the
/// transcript, so this is the only place a user sees them.
library;

import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'strings.dart';
import 'views.dart';

/// The reference's status ladder: running, timed out, cancelled, blocked,
/// failed. A hook that finished cleanly has no status to show at all.
enum HookDetailStatus { running, blocked, failed, cancelled, timedOut }

class HookDetailItem {
  const HookDetailItem({
    required this.key,
    required this.eventName,
    required this.sourceKind,
    required this.status,
    this.blockReason,
    this.durationMs,
  });
  final String key;
  final String eventName;
  final String sourceKind;
  final HookDetailStatus? status;
  final String? blockReason;
  final double? durationMs;
}

/// One item per execution that ran, rows in wire order and executions by
/// hookIndex, the way the reference lists them (buildHookDetailItems).
List<HookDetailItem> buildHookDetailItems(List<HookInvocationView> rows) {
  final items = <HookDetailItem>[];
  for (final row in rows) {
    final executions = [...row.executions]
      ..sort((a, b) => a.hookIndex.compareTo(b.hookIndex));
    for (final e in executions) {
      // A hook the engine admitted and never started did not run, so it is not
      // something the user can be shown as having happened.
      if (!e.didExecute) continue;
      final reason = e.blockReason;
      items.add(HookDetailItem(
        key: '${row.rowId}:${e.hookRunId}',
        eventName: row.eventName,
        sourceKind: e.sourceKind,
        status: hookDetailStatus(e),
        blockReason:
            e.outcome == 'blocked' && reason != null && reason.isNotEmpty
                ? reason
                : null,
        // No duration while it is still running: a number that keeps changing
        // is not a measurement.
        durationMs: e.state == 'running' ? null : e.durationMs,
      ));
    }
  }
  return items;
}

/// `999ms`, `1.50s`, `12.0s` - the reference's rule (formatHookDuration):
/// milliseconds under a second, two decimals of seconds under ten, one above.
String formatHookDuration(double durationMs) {
  final ms = durationMs.round() < 0 ? 0 : durationMs.round();
  if (ms < 1000) return '${ms}ms';
  return '${(ms / 1000).toStringAsFixed(ms < 10000 ? 2 : 1)}s';
}

HookDetailStatus? hookDetailStatus(HookExecutionView e) {
  if (e.state == 'running') return HookDetailStatus.running;
  if (e.outcome == 'timed_out') return HookDetailStatus.timedOut;
  if (e.outcome == 'cancelled') return HookDetailStatus.cancelled;
  if (e.outcome == 'blocked') return HookDetailStatus.blocked;
  if (e.state == 'failed' || e.outcome == 'failed') {
    return HookDetailStatus.failed;
  }
  return null;
}

/// The bar's hook entry: nothing at all when no hook ran, otherwise a button
/// that opens the turn's hook list.
class ReevHookDetailsAction extends StatelessWidget {
  const ReevHookDetailsAction({
    super.key,
    required this.rows,
    required this.turnId,
    this.compact = true,
  });
  final List<HookInvocationView> rows;
  final String turnId;

  /// Same trade-off as the rest of the compact bar: the measured 33pt box with
  /// the 44pt hit target kept on top of it.
  final bool compact;

  @override
  Widget build(BuildContext context) {
    final items = buildHookDetailItems(rows);
    if (items.isEmpty) return const SizedBox.shrink();
    final t = ReevRowStrings.of(context);
    final colors = context.colors;
    final label = t('chat.hooks.label');
    return MenuAnchor(
      style: const MenuStyle(padding: WidgetStatePropertyAll(EdgeInsets.zero)),
      menuChildren: [_details(context, t, items, label)],
      builder: (context, controller, _) => MinHitTarget(
        child: Semantics(
          button: true,
          label: label,
          child: InkWell(
            key: ValueKey('hook-details-trigger-$turnId'),
            onTap: () =>
                controller.isOpen ? controller.close() : controller.open(),
            child: ConstrainedBox(
              constraints: BoxConstraints(
                  minWidth: compact ? 28.3 : ReevSpacing.minTouchTarget,
                  minHeight: compact ? 33 : ReevSpacing.minTouchTarget),
              child: Tooltip(
                message: label,
                child: Icon(Icons.anchor,
                    size: 14, color: colors.foregroundSubtle),
              ),
            ),
          ),
        ),
      ),
    );
  }

  Widget _details(BuildContext context, ReevRowStrings t,
      List<HookDetailItem> items, String label) {
    final colors = context.colors;
    final typography = context.typography;
    return Container(
      key: ValueKey('hook-details-content-$turnId'),
      width: 320,
      constraints: const BoxConstraints(maxHeight: 320),
      decoration: BoxDecoration(
        color: colors.background,
        border: Border.all(color: colors.border),
        borderRadius: BorderRadius.circular(ReevSpacing.s2),
      ),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Container(
            padding: const EdgeInsets.symmetric(
                horizontal: ReevSpacing.s3, vertical: ReevSpacing.s2),
            decoration: BoxDecoration(
              border: Border(bottom: BorderSide(color: colors.border)),
            ),
            child: Text(label,
                style: typography.base
                    .copyWith(color: colors.foreground, fontWeight: FontWeight.w500)),
          ),
          // Not a lazy list: the menu measures its child's intrinsic width
          // (MenuAnchor wraps in an IntrinsicWidth), and a viewport cannot
          // answer that. A turn's hook list is short enough to build whole.
          Flexible(
            child: SingleChildScrollView(
              // The transcript owns the primary controller; a menu that took
              // it too would leave two positions on it and no scrollbar.
              primary: false,
              padding: const EdgeInsets.symmetric(vertical: 2),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  for (final item in items)
                    _HookDetailRow(item: item, strings: t),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}

class _HookDetailRow extends StatelessWidget {
  const _HookDetailRow({required this.item, required this.strings});
  final HookDetailItem item;
  final ReevRowStrings strings;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final typography = context.typography;
    final small = typography.xs.copyWith(color: colors.foregroundSubtle);
    final status = item.status;
    return Padding(
      padding: const EdgeInsets.symmetric(
          horizontal: ReevSpacing.s3, vertical: ReevSpacing.s2),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Flexible(
            child: Text(item.eventName,
                style: typography.sm.copyWith(
                    fontFamily: ReevTypography.monoFamily,
                    color: colors.foreground)),
          ),
          const SizedBox(width: ReevSpacing.s2),
          Flexible(
            child: Wrap(
              alignment: WrapAlignment.end,
              crossAxisAlignment: WrapCrossAlignment.center,
              spacing: ReevSpacing.s2,
              children: [
                Text(strings('chat.hooks.source.${item.sourceKind}'),
                    style: small),
                if (item.durationMs != null)
                  Text(formatHookDuration(item.durationMs!),
                      style: typography.xs
                          .copyWith(color: colors.foregroundSubtle)),
                if (status != null)
                  Row(mainAxisSize: MainAxisSize.min, children: [
                    _StatusIcon(status: status),
                    const SizedBox(width: 4),
                    Text(strings('chat.hooks.state.${status.name}'),
                        style: small),
                    if (item.blockReason != null)
                      // The reason is engine text, usually Latin, sitting in an
                      // Arabic sentence. Isolated left-to-right it keeps its own
                      // order and the colon stays with the status word; without
                      // this the colon jumps to the far side of the phrase.
                      Flexible(
                        child: Directionality(
                          textDirection: TextDirection.ltr,
                          child: Text(': ${item.blockReason}',
                              style: typography.xs
                                  .copyWith(color: colors.warning)),
                        ),
                      ),
                  ]),
              ],
            ),
          ),
        ],
      ),
    );
  }
}

class _StatusIcon extends StatelessWidget {
  const _StatusIcon({required this.status});
  final HookDetailStatus status;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    if (status == HookDetailStatus.running) {
      return SizedBox(
        width: 14,
        height: 14,
        child: CircularProgressIndicator(
            strokeWidth: 2, color: colors.foregroundSubtle),
      );
    }
    final (icon, color) = switch (status) {
      HookDetailStatus.blocked => (Icons.gpp_maybe_outlined, colors.warning),
      HookDetailStatus.timedOut => (Icons.alarm, colors.warning),
      HookDetailStatus.cancelled => (Icons.block, colors.foregroundSubtle),
      _ => (Icons.cancel_outlined, colors.destructive),
    };
    return Icon(icon, size: 14, color: color);
  }
}
