import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_design/reev_design.dart';

import 'strings.dart';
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
  });
  final String copyText;
  final VoidCallback? onEdit;
  final VoidCallback? onFork;

  /// Read-aloud entry (shown only when the host supplies it). [speaking]
  /// turns it into the stop action.
  final VoidCallback? onSpeak;
  final bool speaking;
  final MainAxisAlignment alignment;
  @override
  Widget build(BuildContext context) {
    final t = ReevRowStrings.of(context);
    return Row(mainAxisAlignment: alignment, children: [
      _CopyAction(text: copyText, label: t('chat.message.copy'), copiedLabel: t('chat.message.copy.copied')),
      if (onEdit != null)
        _GhostAction(icon: Icons.edit_outlined, label: t('chat.message.edit'), onTap: onEdit!),
      if (onSpeak != null)
        _GhostAction(
            key: const ValueKey('message-speak'),
            icon: speaking ? Icons.stop_circle_outlined : Icons.volume_up_outlined,
            label: t(speaking ? 'chat.message.stopReading' : 'chat.message.readAloud'),
            onTap: onSpeak!),
      if (onFork != null)
        _GhostAction(icon: Icons.call_split, label: t('chat.message.fork'), onTap: onFork!),
    ]);
  }
}

class _CopyAction extends StatefulWidget {
  const _CopyAction({required this.text, required this.label, required this.copiedLabel});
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
  const _GhostAction({super.key, required this.icon, required this.label, this.onTap, this.color});
  final IconData icon;
  final String label;
  final VoidCallback? onTap;
  final Color? color;
  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return Semantics(
      button: true,
      label: label,
      child: InkWell(
        onTap: onTap,
        child: ConstrainedBox(
          constraints: const BoxConstraints(
              minWidth: ReevSpacing.minTouchTarget, minHeight: ReevSpacing.minTouchTarget),
          child: Tooltip(
            message: label,
            child: Icon(icon, size: 14, color: color ?? colors.foregroundSubtle),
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
        if (tag != null || v.guided)
          Padding(
            padding: const EdgeInsetsDirectional.only(bottom: ReevSpacing.s1),
            child: Text([?tag, if (v.guided) t('chat.row.guided')].join(' · '), style: small),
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
          text: visible,
          attachments: [
            for (final a in v.attachments) ReevChip(kind: ReevChipKind.file, label: '\u2066$a\u2069'),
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
      {super.key, required this.view, this.textBuilder, this.onFork, this.onSpeak, this.speaking = false});
  final AssistantTextView view;
  final Widget Function(BuildContext, String text, bool streaming)? textBuilder;

  /// Fork entry (reference: only when the host supplies onFork). Null hides
  /// the fork action; copy is always offered once the turn completes.
  final VoidCallback? onFork;

  /// Read-aloud entry; null hides it. [speaking] shows the stop state.
  final VoidCallback? onSpeak;
  final bool speaking;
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
        if (view.state == 'complete' && !view.hideActions)
          ReevMessageActions(
              copyText: view.copyText ?? view.text, onFork: onFork, onSpeak: onSpeak, speaking: speaking),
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
