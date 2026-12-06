import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_state/reev_state.dart'
    show ComposerInsert, composerCommandBusProvider;

import '../l10n/app_localization.dart';
import 'suggested_scenes.dart';

/// Original ConversationDraftSuggestedPrompts: horizontally scrolling
/// suggestion chips under the draft composer. Chips 1-3 replace the draft
/// text via the composer insert bus (reference replacePlainPrompt); the
/// idle-task chip opens automations (reference onOpenAutomations('idle')).
class SuggestedPrompts extends ConsumerStatefulWidget {
  const SuggestedPrompts({
    super.key,
    this.onOpenAutomations,
    this.listKey = const ValueKey('home.suggestions'),
  });
  final VoidCallback? onOpenAutomations;

  /// The scroll view's key. Home keeps its historical key; an empty session
  /// passes its own so the two can be asserted apart.
  final Key listKey;

  @override
  ConsumerState<SuggestedPrompts> createState() => _SuggestedPromptsState();
}

class _SuggestedPromptsState extends ConsumerState<SuggestedPrompts> {
  final _scroll = ScrollController();
  double _offset = 0;
  double _max = 0;

  @override
  void initState() {
    super.initState();
    _scroll.addListener(_sync);
  }

  @override
  void dispose() {
    _scroll.removeListener(_sync);
    _scroll.dispose();
    super.dispose();
  }

  /// Track where the row is so the fade can say what the row cannot: that there
  /// is more of it. Measured, not assumed - a row that fits has no fade at all.
  void _sync() {
    if (!_scroll.hasClients || !mounted) return;
    final p = _scroll.position;
    if (p.pixels == _offset && p.maxScrollExtent == _max) return;
    setState(() {
      _offset = p.pixels;
      _max = p.maxScrollExtent;
    });
  }

  @override
  Widget build(BuildContext context) {
    final r = context.r;
    void insert(String prompt) => ref
        .read(composerCommandBusProvider)
        .requestInsert(ComposerInsert(prompt));
    // Served first, local four as the floor. An empty answer, a missing
    // transport or a business error all read as "nothing served", which is why
    // the row can never come up empty.
    final served = ref.watch(suggestedSceneChipsProvider).valueOrNull ?? const <SceneSuggestion>[];
    final items = <(IconData, String, VoidCallback)>[
      if (served.isNotEmpty)
        for (final s in served)
          if (!s.opensAutomations || widget.onOpenAutomations != null)
            (
              s.icon ?? Icons.auto_awesome_outlined,
              s.label,
              s.opensAutomations
                  ? () => widget.onOpenAutomations!()
                  : () => insert(s.prompt),
            ),
    ];
    final local = <(IconData, String, VoidCallback)>[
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
      if (widget.onOpenAutomations != null)
        (
          Icons.schedule,
          r.homeSuggestionIdleTaskLabel,
          () => widget.onOpenAutomations!(),
        ),
    ];
    if (items.isEmpty) items.addAll(local);
    final colors = context.colors;
    return LayoutBuilder(
      builder: (context, cons) {
        // The row can be taller than the screen: measured at 390 dp the four
        // chips need 565.7 (en) / 546.2 (ar) against a 358 viewport, so the
        // third chip is cut mid-word. Without an edge the cut reads as a broken
        // layout rather than as more content, which is why the fade exists -
        // and why it is absent when everything fits.
        WidgetsBinding.instance.addPostFrameCallback((_) => _sync());
        final showLeading = _offset > 0.5;
        final showTrailing = _max - _offset > 0.5;
        return Stack(
          children: [
            SingleChildScrollView(
              controller: _scroll,
              key: widget.listKey,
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
                        SuggestedPromptChip(
                          icon: icon,
                          label: label,
                          onTap: onTap,
                        ),
                        if (icon != items.last.$1) const SizedBox(width: 16),
                      ],
                    ],
                  ),
                ),
              ),
            ),
            if (showLeading)
              _EdgeFade(
                key: const ValueKey('suggested.fade.leading'),
                color: colors.background,
                atStart: true,
              ),
            if (showTrailing)
              _EdgeFade(
                key: const ValueKey('suggested.fade.trailing'),
                color: colors.background,
                atStart: false,
              ),
          ],
        );
      },
    );
  }
}

/// The scroll affordance: a short gradient in the surface colour over the edge
/// that has content beyond it. IgnorePointer so it never eats a tap meant for a
/// chip underneath.
class _EdgeFade extends StatelessWidget {
  const _EdgeFade({super.key, required this.color, required this.atStart});
  final Color color;
  final bool atStart;

  @override
  Widget build(BuildContext context) {
    return PositionedDirectional(
      top: 0,
      bottom: 0,
      width: 28,
      start: atStart ? 0 : null,
      end: atStart ? null : 0,
      child: IgnorePointer(
        child: DecoratedBox(
          decoration: BoxDecoration(
            gradient: LinearGradient(
              begin: atStart
                  ? AlignmentDirectional.centerStart
                  : AlignmentDirectional.centerEnd,
              end: atStart
                  ? AlignmentDirectional.centerEnd
                  : AlignmentDirectional.centerStart,
              colors: [color, color.withValues(alpha: 0)],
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
                  color: dark ? const Color(0xFF1F1F1F) : colors.border,
                ),
              ),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  Icon(
                    icon,
                    size: 16,
                    color:
                        (dark
                                ? const Color(0xFFB2B2B2)
                                : colors.foregroundSubtle)
                            .withValues(alpha: 0.7),
                  ),
                  const SizedBox(width: 6),
                  ConstrainedBox(
                    constraints: const BoxConstraints(maxWidth: 256),
                    child: Text(
                      label,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: context.typography.sm.copyWith(
                        fontSize: 13.3,
                        color: dark
                            ? const Color(0xFFB2B2B2)
                            : colors.foreground,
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
