import 'package:material_ui/material_ui.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_design/reev_design.dart';

import 'strings.dart';
import 'views.dart';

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
  const ReevUserInputRow({super.key, required this.view});
  final UserInputView view;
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
      ],
    );
  }
}

/// assistantText. [textBuilder] lets the markdown track plug in; default is
/// selectable plain text. Streaming shows the working dot; interrupted and
/// failed end states get a muted note.
class ReevAssistantTextRow extends StatelessWidget {
  const ReevAssistantTextRow({super.key, required this.view, this.textBuilder});
  final AssistantTextView view;
  final Widget Function(BuildContext, String text, bool streaming)? textBuilder;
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
