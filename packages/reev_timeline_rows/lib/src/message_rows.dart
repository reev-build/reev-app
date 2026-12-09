import 'package:flutter/services.dart';
import 'package:intl/intl.dart' as intl;
import 'package:material_ui/material_ui.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_design/reev_design.dart';

import 'hook_details.dart';
import 'row_clock.dart';
import 'strings.dart';
import 'bot_group.dart';
import 'views.dart';

/// Message action bar (reference ConversationRowView MessageActions): ghost
/// 14px icons, always visible on touch (the reference shows the bar
/// unconditionally on hover:none devices; this package is touch-only).
/// Hit areas stay 48dp per the design rules. Copy swaps to a check for
/// 1200ms, like the reference CopyRowAction.
class ReevMessageActions extends StatelessWidget {
  const ReevMessageActions({
    super.key,
    required this.copyText,
    this.onEdit,
    this.onFork,
    this.onSpeak,
    this.speaking = false,
    this.alignment = MainAxisAlignment.start,
    this.compact = false,
    this.timeText,
    this.showEdit = false,
    this.feedback,
    this.onFeedback,
    this.onRetryStronger,
    this.hookInvocations = const [],
    this.hookTurnId,
  });

  /// The rating stored on the reply and the sink for a new one. The pair is
  /// drawn only when the host supplies [onFeedback], on a complete reply
  /// (reference ConversationRowView MessageActions, v4:1483-1564).
  final String? feedback;
  final Future<bool> Function(String? feedback)? onFeedback;

  /// User bar (old app): the pencil is always drawn; inert until the host
  /// supplies [onEdit].
  final bool showEdit;

  final String? timeText;

  /// Old-app spacing: the bar lays out 33dp tall (icon centred) instead of
  /// 48. 33dp is the video-measured value (bubble to next row 59.4pt); the
  /// 48dp accessibility floor was consciously set aside. Revisit if this
  /// ships to real users.
  final bool compact;
  final String copyText;
  final VoidCallback? onEdit;
  final VoidCallback? onFork;

  /// Retry this answer with a stronger model. Null hides the entry: the host
  /// offers it only on the last complete answer of a session that has not
  /// reached its top tier (reference ConversationAssistantTextActions
  /// `onRetry`, v4/ConversationRowView.tsx:1726 @82a618d4).
  final VoidCallback? onRetryStronger;

  /// The turn's hook invocations, for the details entry.
  ///
  /// The reference does not draw hooks as transcript rows: it puts them behind
  /// this bar's details control, which takes exactly these two inputs
  /// (ConversationHookDetailsAction, rows + turnId, ConversationRowView.tsx:1547).
  /// The entry draws only when the turn has hooks that ran, and the popover is
  /// the control's own - there is no host callback behind it.
  final List<HookInvocationView> hookInvocations;
  final String? hookTurnId;

  /// Read-aloud entry (shown only when the host supplies it). [speaking]
  /// turns it into the stop action.
  final VoidCallback? onSpeak;
  final bool speaking;
  final MainAxisAlignment alignment;
  @override
  Widget build(BuildContext context) {
    final t = ReevRowStrings.of(context);
    final bar = Row(mainAxisAlignment: alignment, children: [
      _CopyAction(compact: compact, text: copyText, label: t('chat.message.copy'), copiedLabel: t('chat.message.copy.copied')),
      if (onFeedback != null)
        _FeedbackActions(
            feedback: feedback, onFeedback: onFeedback!, compact: compact),
      if (onEdit != null || showEdit)
        _GhostAction(compact: compact, icon: Icons.edit_outlined, label: t('chat.message.edit'), onTap: onEdit),
      if (onSpeak != null)
        _GhostAction(
            key: const ValueKey('message-speak'),
            icon: speaking ? Icons.stop_circle_outlined : Icons.volume_up_outlined,
            label: t(speaking ? 'chat.message.stopReading' : 'chat.message.readAloud'),
            onTap: onSpeak!),
      if (onFork != null)
        _GhostAction(icon: Icons.call_split, label: t('chat.message.fork'), onTap: onFork!),
      if (hookInvocations.isNotEmpty && hookTurnId != null)
        ReevHookDetailsAction(
            rows: hookInvocations, turnId: hookTurnId!, compact: compact),
      if (onRetryStronger != null)
        _GhostAction(
            key: const ValueKey('message-retry-stronger'),
            compact: compact,
            icon: Icons.trending_up,
            label: t('chat.message.retryStronger'),
            onTap: onRetryStronger),
      if (timeText != null)
        Padding(
          padding: EdgeInsetsDirectional.only(start: compact ? 3.7 : 4),
          child: Directionality(
            textDirection: TextDirection.ltr,
            child: Text(timeText!,
                maxLines: 1,
                style: context.typography.sm.copyWith(color: context.colors.foregroundSubtle)),
          ),
        ),
    ]);
    if (!compact) return bar;
    // Compact bars: the video's outer glyph sits 13.2pt from the screen edge,
    // ours landed ~25pt in, inside the row margin. Pull the bar 11.8pt toward
    // the edge it is aligned to (measured in the 149c render, 3x).
    final rtl = Directionality.of(context) == TextDirection.rtl;
    final toEnd = alignment == MainAxisAlignment.end;
    final sign = (toEnd ? 1 : -1) * (rtl ? -1 : 1);
    return Transform.translate(offset: Offset(sign * 11.8, 0), child: bar);
  }
}

class _CopyAction extends StatefulWidget {
  const _CopyAction({required this.compact, required this.text, required this.label, required this.copiedLabel});
  final bool compact;
  final String text;
  final String label;
  final String copiedLabel;
  @override
  State<_CopyAction> createState() => _CopyActionState();
}

class _CopyActionState extends State<_CopyAction> {
  bool _copied = false;
  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return _GhostAction(
      compact: widget.compact,
      icon: _copied ? Icons.check : Icons.content_copy,
      color: _copied ? colors.success : null,
      label: _copied ? widget.copiedLabel : widget.label,
      onTap: widget.text.isEmpty
          ? null
          : () async {
              await Clipboard.setData(ClipboardData(text: widget.text));
              if (!mounted) return;
              setState(() => _copied = true);
              Future.delayed(const Duration(milliseconds: 1200), () {
                if (mounted) setState(() => _copied = false);
              });
            },
    );
  }
}

class _GhostAction extends StatelessWidget {
  /// Compact bar: glyph pitch 28.3pt (video frame at 92 s: centres 30px apart
  /// x 0.9424) instead of the 48dp box. Same conscious trade-off as the 33dp
  /// height.
  final bool compact;
  const _GhostAction({super.key, this.compact = false, required this.icon, required this.label, this.onTap, this.color});
  final IconData icon;
  final String label;
  final VoidCallback? onTap;
  final Color? color;
  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    // The compact bar is 33dp tall with a 28.3pt glyph pitch, both measured off
    // the reference video, so its own box is under the 44pt tap floor. The
    // visuals stay as measured and the hit and semantics rects do not: a
    // control a thumb misses is not a design decision, it is a miss.
    return MinHitTarget(
      child: Semantics(
        button: true,
        label: label,
        child: InkWell(
          onTap: onTap,
          child: ConstrainedBox(
            constraints: BoxConstraints(
                minWidth: compact ? 28.3 : ReevSpacing.minTouchTarget,
                minHeight: compact ? 33 : ReevSpacing.minTouchTarget),
            child: Tooltip(
              message: label,
              child: Icon(icon, size: 14, color: color ?? colors.foregroundSubtle),
            ),
          ),
        ),
      ),
    );
  }
}

/// turnHeader. The original renders a muted one-line "turn · origin · state"
/// under a bottom border (it is a boundary marker, not a card).
class ReevTurnHeaderRow extends StatelessWidget {
  const ReevTurnHeaderRow({super.key, required this.view});
  final TurnHeaderView view;
  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final t = ReevRowStrings.of(context);
    return Container(
      width: double.infinity,
      padding: const EdgeInsetsDirectional.symmetric(vertical: ReevSpacing.s1),
      decoration: BoxDecoration(border: Border(bottom: BorderSide(color: colors.border))),
      child: Text(
        '${t('chat.row.turn')} · ${t.enumLabel('chat.row.turn.${view.origin}', view.origin)} · ${t.enumLabel('chat.row.turn.state.${view.state}', view.state)}',
        style: context.typography.sm.copyWith(color: colors.foregroundSubtle),
      ),
    );
  }
}

/// A topic-history attachment reads as a pill with its message count, not as
/// a file name: it is the group's own history, not something the user attached.
String _attachmentLabel(BuildContext context, UserInputView v, int i) {
  final rows = v.attachmentRows;
  final row = i < rows.length ? rows[i] : const <String, dynamic>{};
  if (row['sourceKind'] == 'topic-history') {
    final count = row['messageCount'] is num ? (row['messageCount'] as num).toInt() : 0;
    return ReevL10n.of(context).chatAttachmentsTopicHistory(count);
  }
  return '\u2066${v.attachments[i]}\u2069';
}

/// userInput: bubble at the end edge; non-user origins get a small origin
/// label; engine-appended epilogue folds into a disclosure; guided steer tag.
class ReevUserInputRow extends StatefulWidget {
  const ReevUserInputRow({super.key, required this.view, this.onEdit});
  final UserInputView view;

  /// Edit entry (reference: only when the host supplies onEdit). Null hides
  /// the edit action; copy is always offered.
  final VoidCallback? onEdit;
  @override
  State<ReevUserInputRow> createState() => _ReevUserInputRowState();
}

class _ReevUserInputRowState extends State<ReevUserInputRow> {
  bool _open = false;
  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final t = ReevRowStrings.of(context);
    final v = widget.view;
    final (visible, epilogue) = v.split;
    final tag = v.origin == 'realUser' ? null : t('chat.row.origin.${v.origin}');
    final small = context.typography.sm.copyWith(color: colors.foregroundSubtle);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.end,
      children: [
        // A steer still waiting to be consumed: the reference renders it as a
        // timeline row with a status label (ConversationPendingGuideList).
        // A pill, not a plain tag, so it reads at a glance as "not yet used"
        // and cannot be mistaken for the "Guided" tag a consumed steer wears.
        if (v.steerPending)
          Padding(
            padding: const EdgeInsetsDirectional.only(bottom: ReevSpacing.s1),
            child: Container(
              key: const Key('steer-pending-pill'),
              padding: const EdgeInsetsDirectional.symmetric(
                  horizontal: ReevSpacing.s2, vertical: 2),
              decoration: BoxDecoration(
                color: colors.card,
                border: Border.all(color: colors.cardBorder),
                borderRadius: BorderRadius.circular(999),
              ),
              child: Text(
                v.steerPendingLabel.isNotEmpty
                    ? v.steerPendingLabel
                    : t('chat.message.turnSteer.pending'),
                style: small,
              ),
            ),
          ),
        if (tag != null || v.guided)
          Padding(
            padding: const EdgeInsetsDirectional.only(bottom: ReevSpacing.s1),
            child: Text([?tag, if (v.guided) t('chat.row.guided')].join(' · '), style: small),
          ),
        if (v.botGroupSource != null)
          Padding(
            padding: const EdgeInsetsDirectional.only(top: ReevSpacing.s1),
            child: Tooltip(
              message: v.botGroupSource!.senderId,
              child: Text(
                botGroupSenderLabel(v.botGroupSource!),
                style: small.copyWith(color: colors.foregroundSubtle),
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
              ),
            ),
          ),
        if (v.source?['kind'] == 'genUi')
          Padding(
            padding: const EdgeInsetsDirectional.only(top: ReevSpacing.s1),
            child: Text(
              // Canonical catalog ids (i18n): keep the bidi isolates.
              ReevL10n.of(context).genUiFrom(
                  v.source!['title'] is String ? v.source!['title'] as String : 'Gen UI'),
              style: small.copyWith(color: colors.foregroundSubtlest),
            ),
          ),
        if (v.source?['kind'] == 'pluginUi')
          Padding(
            padding: const EdgeInsetsDirectional.only(top: ReevSpacing.s1),
            child: Text(
              ReevL10n.of(context).pluginUiFromPlugin(
                  v.source!['pluginId'] is String ? v.source!['pluginId'] as String : 'plugin'),
              style: small.copyWith(color: colors.foregroundSubtlest),
            ),
          ),
        ReevUserBubble(
          // Old app (dark): near-black bubble, thin border.
          fillColor: Theme.of(context).brightness == Brightness.dark
              ? const Color(0xFF101010)
              : null,
          borderColor: Theme.of(context).brightness == Brightness.dark
              ? const Color(0xFF1E1E1E)
              : null,
          text: visible,
          attachments: [
            for (var i = 0; i < v.attachments.length; i++)
              ReevChip(
                kind: ReevChipKind.file,
                label: _attachmentLabel(context, v, i),
              ),
          ],
          actions: epilogue.isEmpty
              ? null
              : Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    InkWell(
                      onTap: () => setState(() => _open = !_open),
                      child: ConstrainedBox(
                        constraints: const BoxConstraints(minHeight: ReevSpacing.minTouchTarget),
                        child: Row(mainAxisSize: MainAxisSize.min, children: [
                          Icon(_open ? Icons.expand_less : Icons.expand_more, size: 18, color: colors.foregroundSubtle),
                          const SizedBox(width: 4),
                          Flexible(child: Text(t(_open ? 'chat.row.epilogue.hide' : 'chat.row.epilogue.show'), style: small)),
                        ]),
                      ),
                    ),
                    if (_open) Text(epilogue, style: small),
                  ],
                ),
        ),
        // Reference: the action bar is always visible on touch devices.
        ReevMessageActions(
          copyText: v.text,
          onEdit: widget.onEdit,
          alignment: MainAxisAlignment.end,
          compact: true,
          showEdit: true,
        ),
      ],
    );
  }
}

/// assistantText. [textBuilder] lets the markdown track plug in; default is
/// selectable plain text. Streaming shows the working dot; interrupted and
/// failed end states get a muted note.
class ReevAssistantTextRow extends StatelessWidget {
  const ReevAssistantTextRow(
      {super.key, required this.view, this.textBuilder, this.onFork, this.onSpeak, this.speaking = false, this.onFeedback, this.onRetryStronger, this.hookInvocations = const [], this.hookTurnId});
  final List<HookInvocationView> hookInvocations;
  final String? hookTurnId;
  final AssistantTextView view;
  final Widget Function(BuildContext, String text, bool streaming)? textBuilder;

  /// Fork entry (reference: only when the host supplies onFork). Null hides
  /// the fork action; copy is always offered once the turn completes.
  final VoidCallback? onFork;

  /// Read-aloud entry; null hides it. [speaking] shows the stop state.
  final VoidCallback? onSpeak;
  final bool speaking;

  /// Like / dislike sink: the new rating, or null to clear it. False means the
  /// write did not land, and the pair goes back to the row's value. Null hides
  /// the pair, the same way a missing onFork hides the fork entry.
  final Future<bool> Function(String? feedback)? onFeedback;

  /// Retry with a stronger model: the host supplies it on the last complete
  /// answer only, and the bar draws it there (row 78).
  final VoidCallback? onRetryStronger;
  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final t = ReevRowStrings.of(context);
    final body = textBuilder?.call(context, view.text, view.streaming) ??
        SelectableText(view.text,
            style: context.typography.base.copyWith(
                color: colors.foreground, fontWeight: FontWeight.w500));
    final note = switch (view.state) {
      'interrupted' => t('chat.row.state.interrupted'),
      'failed' => t('chat.row.state.failed'),
      _ => null,
    };
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        body,
        if (view.streaming)
          const Padding(
            padding: EdgeInsetsDirectional.only(top: ReevSpacing.s1),
            child: ReevWorkingDot(),
          ),
        if (note != null)
          Padding(
            padding: const EdgeInsetsDirectional.only(top: ReevSpacing.s1),
            child: Text(
              note,
              style: context.typography.sm.copyWith(
                color: view.state == 'failed' ? colors.destructive : colors.foregroundSubtle,
              ),
            ),
          ),
        // Reference: the action bar shows only on complete assistant text
        // (never streaming, interrupted or failed), always visible on touch.
        // And only on the segment the host marks as the turn's tail: the host
        // sets hideActions on every other segment of a turn, because a turn
        // that keeps working after a text segment (tools, another thought) has
        // not ended its reply there. Without that, the bar drew the end of a
        // message in the middle of one turn.
        if (view.state == 'complete' && !view.hideActions)
          ReevMessageActions(
              // The anchor glyph used to be how tests found a reply's bar.
              // The reference has no anchor, so the bar says what it is.
              key: const ValueKey('reply-actions'),
              copyText: view.copyText ?? view.text,
              onFork: onFork,
              onSpeak: onSpeak,
              speaking: speaking,
              compact: true,
              feedback: view.feedback,
              onFeedback: onFeedback,
              onRetryStronger: onRetryStronger,
              hookInvocations: hookInvocations,
              hookTurnId: hookTurnId,
              timeText: replyTimeLabel(context, view.createdAtMs,
                  now: ReevRowClock.of(context)())),
        // The reference's second mount: a turn that ran hooks but has no reply
        // bar to carry them still offers the entry, alone. That is the case
        // someone most wants to reach - a hook blocked or failed and the reply
        // never completed - and ConversationTurnGroup draws a bar holding just
        // the hook details when there is no assistant action bar for it.
        if (view.state != 'complete' &&
            !view.hideActions &&
            hookInvocations.isNotEmpty &&
            hookTurnId != null)
          Align(
            alignment: AlignmentDirectional.centerStart,
            child: ReevHookDetailsAction(
                rows: hookInvocations, turnId: hookTurnId!, compact: true),
          ),
      ],
    );
  }
}

/// reasoning: collapsed by default; hidden while streaming with no text yet.
/// Label "Thinking" while streaming, "Thought for N seconds" when done.
class ReevReasoningRowView extends StatelessWidget {
  const ReevReasoningRowView({super.key, required this.view});
  final ReasoningView view;
  @override
  Widget build(BuildContext context) {
    if (view.streaming && view.text.isEmpty) return const SizedBox.shrink();
    final t = ReevRowStrings.of(context);
    final secs = view.durationSeconds;
    final label = view.streaming
        ? t('chat.reasoning.thinking')
        : secs == null
            ? t('chat.reasoning.thought')
            : '${t('chat.reasoning.thought')} · ${t('chat.reasoning.durationSeconds', {'seconds': secs})}';
    return ReevReasoningRow(label: label, text: view.text, streaming: view.streaming);
  }
}

/// The timestamp beside a reply, in the reference's four shapes
/// (v4/messageTimeLabel.ts:91-113): the time alone for today, "Yesterday
/// 14:05" for yesterday, month-day-time earlier this year, and
/// year-month-day-time before that. A 12-hour clock with no date at all made
/// yesterday's reply look like a fresh one.
String? replyTimeLabel(BuildContext context, int? createdAtMs, {DateTime? now}) {
  if (createdAtMs == null) return null;
  final at = DateTime.fromMillisecondsSinceEpoch(createdAtMs);
  final n = now ?? DateTime.now();
  final m = MaterialLocalizations.of(context);
  final time = clockTime(context, at);
  bool sameDay(DateTime a, DateTime b) =>
      a.year == b.year && a.month == b.month && a.day == b.day;
  if (sameDay(at, n)) return time;
  if (sameDay(at, n.subtract(const Duration(days: 1)))) {
    return ReevRowStrings.of(context)('chat.message.time.yesterday', {'time': time});
  }
  if (at.year == n.year) return '${m.formatShortMonthDay(at)}, $time';
  return '${m.formatFullDate(at)}, $time';
}

/// The time of day in the reader's own clock.
///
/// The reference reads the hour cycle from the locale and pads the hour only
/// where the locale uses a 24-hour clock (v4/messageTimeLabel.ts
/// `resolveHourDigits`: h11/h12 get `numeric`, everything else `2-digit`). A
/// hard-coded 12-hour clock printed "2:05 PM" to every reader, including the
/// ones whose locale says "14:05".
String clockTime(BuildContext context, DateTime at) {
  final locale = Localizations.localeOf(context).toLanguageTag();
  try {
    return intl.DateFormat.jm(locale).format(at);
  } catch (_) {
    // A locale intl has no data for keeps the old behaviour rather than
    // throwing inside a row build.
    return MaterialLocalizations.of(context)
        .formatTimeOfDay(TimeOfDay.fromDateTime(at),
            alwaysUse24HourFormat: false);
  }
}

/// The like / dislike pair on a complete reply.
///
/// Lit state is the row's own rating ([feedback]); this widget holds a copy
/// only so the tap shows immediately. A dispatch that does not land - a false
/// return or a throw - puts the pair back to what the row says, because a lit
/// thumb that was never stored is a lie the user cannot see through.
/// Reference: ConversationRowView MessageActions (v4:1483-1564) inside the one
/// complete-only action row.
class _FeedbackActions extends StatefulWidget {
  const _FeedbackActions(
      {required this.feedback, required this.onFeedback, this.compact = false});
  final String? feedback;
  final Future<bool> Function(String? feedback) onFeedback;
  final bool compact;
  @override
  State<_FeedbackActions> createState() => _FeedbackActionsState();
}

class _FeedbackActionsState extends State<_FeedbackActions> {
  String? _local;

  @override
  void initState() {
    super.initState();
    _local = widget.feedback;
  }

  @override
  void didUpdateWidget(_FeedbackActions old) {
    super.didUpdateWidget(old);
    // The row is the authority: a projection that arrives after the tap
    // replaces whatever the tap put here.
    if (widget.feedback != old.feedback) _local = widget.feedback;
  }

  Future<void> _tap(String tapped) async {
    final previous = _local;
    // Re-tapping the lit one clears it, so like -> dislike is one dispatch.
    final next = previous == tapped ? null : tapped;
    setState(() => _local = next);
    var landed = false;
    try {
      landed = await widget.onFeedback(next);
    } catch (_) {
      landed = false;
    }
    if (!landed && mounted) setState(() => _local = previous);
  }

  @override
  Widget build(BuildContext context) {
    final t = ReevRowStrings.of(context);
    final colors = context.colors;
    final up = _local == 'like';
    final down = _local == 'dislike';
    return Row(mainAxisSize: MainAxisSize.min, children: [
      _GhostAction(
        key: const ValueKey('message-like'),
        compact: widget.compact,
        icon: up ? Icons.thumb_up : Icons.thumb_up_outlined,
        label: t(up ? 'chat.message.liked' : 'chat.message.like'),
        color: up ? colors.foreground : null,
        onTap: () => _tap('like'),
      ),
      _GhostAction(
        key: const ValueKey('message-dislike'),
        compact: widget.compact,
        icon: down ? Icons.thumb_down : Icons.thumb_down_outlined,
        label: t(down ? 'chat.message.disliked' : 'chat.message.dislike'),
        color: down ? colors.foreground : null,
        onTap: () => _tap('dislike'),
      ),
    ]);
  }
}
