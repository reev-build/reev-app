import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_state/reev_state.dart'
    show ComposerInsert, composerCommandBusProvider;

import '../l10n/app_localization.dart';

/// Original ConversationDraftSuggestedPrompts: horizontally scrolling
/// suggestion chips under the draft composer. Chips 1-3 replace the draft
/// text via the composer insert bus (reference replacePlainPrompt); the
/// idle-task chip opens automations (reference onOpenAutomations('idle')).
class SuggestedPrompts extends ConsumerWidget {
  const SuggestedPrompts({
    this.onOpenAutomations,
    this.listKey = const ValueKey('home.suggestions'),
  });
  final VoidCallback? onOpenAutomations;

  /// The scroll view's key. Home keeps its historical key; an empty session
  /// passes its own so the two can be asserted apart.
  final Key listKey;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final r = context.r;
    void insert(String prompt) => ref
        .read(composerCommandBusProvider)
        .requestInsert(ComposerInsert(prompt));
    final items = <(IconData, String, VoidCallback)>[
      (
        Icons.alarm,
        r.homeSuggestionWeeklySummaryLabel,
        () => insert(r.homeSuggestionWeeklySummaryPrompt),
      ),
      (
        Icons.bug_report_outlined,
        r.homeSuggestionErrorFixLabel,
        () => insert(r.homeSuggestionErrorFixPrompt),
      ),
      (
        Icons.slideshow_outlined,
        r.homeSuggestionPptLabel,
        () => insert(r.homeSuggestionPptPrompt),
      ),
      if (onOpenAutomations != null)
        (
          Icons.schedule,
          r.homeSuggestionIdleTaskLabel,
          () => onOpenAutomations!(),
        ),
    ];
    return LayoutBuilder(
      builder: (context, cons) => SingleChildScrollView(
        key: listKey,
        scrollDirection: Axis.horizontal,
        child: ConstrainedBox(
          // Reference ConversationDraftSuggestedPrompts: `mx-auto w-max`, so
          // the group is centred while it fits and scrolls from the left
          // edge when it does not.
          constraints: BoxConstraints(minWidth: cons.maxWidth),
          child: Center(
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                for (final (icon, label, onTap) in items) ...[
                  SuggestedPromptChip(icon: icon, label: label, onTap: onTap),
                  if (icon != items.last.$1) const SizedBox(width: 16),
                ],
              ],
            ),
          ),
        ),
      ),
    );
  }
}

class SuggestedPromptChip extends StatelessWidget {
  const SuggestedPromptChip({
    required this.icon,
    required this.label,
    required this.onTap,
  });
  final IconData icon;
  final String label;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final dark = Theme.of(context).brightness == Brightness.dark;
    return Semantics(
      button: true,
      label: label,
      child: InkWell(
        key: ValueKey('suggested.prompt.$label'),
        borderRadius: context.shape.lgRadius,
        onTap: onTap,
        // 48dp tap box around the 32pt visual chip.
        child: SizedBox(
          height: 48,
          child: Center(
            child: Container(
              height: 32,
              padding: const EdgeInsetsDirectional.only(start: 12, end: 12),
              decoration: BoxDecoration(
                borderRadius: BorderRadius.circular(8),
                border: Border.all(
                    color: dark ? const Color(0xFF1F1F1F) : colors.border),
              ),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  Icon(icon,
                      size: 16,
                      color: (dark
                              ? const Color(0xFFB2B2B2)
                              : colors.foregroundSubtle)
                          .withValues(alpha: 0.7)),
                  const SizedBox(width: 6),
                  ConstrainedBox(
                    constraints: const BoxConstraints(maxWidth: 256),
                    child: Text(
                      label,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: context.typography.sm.copyWith(
                        fontSize: 13.3,
                        color: dark ? const Color(0xFFB2B2B2) : colors.foreground,
                      ),
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}
