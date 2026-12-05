import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_state/reev_state.dart'
    show ComposerInsert, composerCommandBusProvider;

import 'package:reev_screens/reev_screens.dart';

import '../l10n/app_localization.dart';
import '../shell/attach.dart';
import '../shell/client_actions.dart';

/// Original mobile home: greeting, composer card, suggestion chips. Draft
/// composer (sessionId null): first send creates the session.
/// Home screen pixel spec (points), from the old app's screenshot.
const double kHomeGreetingTop = 306.7;
const double kHomeGreetingHeight = 25.3;
const double kHomeGreetingToCard = 52.7;
const double kHomeCardToChips = 24; // card bottom to chip top (visual)
const Color kHomeDarkPage = Color(0xFF000000);
const Color kHomeDarkCard = Color(0xFF0A0A0A);
const double kHomeCardRadius = 21.3;
const double kHomeProjectZone = 55.3;
const double kHomeFocusLift = 82.2;
const double kHomeFocusNarrow = 14.2;

class HomeScreen extends StatelessWidget {
  const HomeScreen({
    super.key,
    required this.composerKey,
    this.accessControl,
    this.onBrowseFolder,
    this.workspaceLabel,
    this.onSent,
    this.onManageModels,
    this.greetingClock,
    this.onOpenAutomations,
  });
  final ComposerKey composerKey;

  /// Test seam for the time-of-day greeting; production uses DateTime.now.
  final DateTime Function()? greetingClock;

  /// "Manage models" entry; defaults to the sign-in / add-key sheet.
  final VoidCallback? onManageModels;

  /// Original mobile flow: an accepted send from the home composer opens the
  /// task. Called with the composer's session id (null when the draft send
  /// went out without a prewarmed id).
  final void Function(String? sessionId)? onSent;

  /// Access-mode selector control (user ruling 7:34): anchored dropdown,
  /// wired on the draft path too.
  final Widget? accessControl;

  /// Original composer workspace menu entry "new task in a chosen folder":
  /// opens the host directory browser; the chosen folder becomes the draft's
  /// workspace.
  final VoidCallback? onBrowseFolder;

  /// Current folder name shown on the workspace chip.
  final String? workspaceLabel;

  /// Original onOpenAutomations('idle'): the idle-task suggestion chip opens
  /// the automations screen. Null hides that chip (never a dead button).
  final VoidCallback? onOpenAutomations;

  @override
  Widget build(BuildContext context) {
    final r = context.r;
    final colors = context.colors;
    // Pixel spec measured from the old app's screenshot (360x800 pt, y from the
    // top of the screen incl. the status bar): greeting band y 306.7 to 332,
    // card top 384.7 (52.7 below the greeting), chips 22 under the card.
    // Fixed offsets, no Spacers: the content sits in the upper two thirds.
    final dark = Theme.of(context).brightness == Brightness.dark;
    final kb = MediaQuery.viewInsetsOf(context).bottom > 0;
    return ColoredBox(
      color: dark ? kHomeDarkPage : colors.background,
      child: _FocusBuilder(
        builder: (context, focused) => CustomScrollView(
        key: const ValueKey('home.scroll'),
        slivers: [
          SliverToBoxAdapter(
            // Old app, composer focused with the keyboard up: the whole block
            // moves up 82.2pt and the right edge pulls in 14.2pt (video).
            child: AnimatedPadding(
              duration: const Duration(milliseconds: 250),
              curve: Curves.easeOutCubic,
              padding: EdgeInsetsDirectional.fromSTEB(
                16,
                focused && kb ? kHomeGreetingTop - kHomeFocusLift : kHomeGreetingTop,
                focused && kb ? 16 + kHomeFocusNarrow : 16,
                16 + MediaQuery.viewPaddingOf(context).bottom,
              ),
              child: Column(
                children: [
                  _TimeGreeting(clock: greetingClock),
                  const SizedBox(height: kHomeGreetingToCard),
                  _composer(context, r, colors),
                  const SizedBox(height: kHomeCardToChips - 8),
                  _SuggestionChips(onOpenAutomations: onOpenAutomations),
                ],
              ),
            ),
          ),
        ],
      ),
      ),
    );
  }

  Widget _composer(BuildContext context, ReevL10n r, ReevColors colors) {
    final dark = Theme.of(context).brightness == Brightness.dark;
    return Column(
        children: [
          Consumer(
            builder: (context, ref, _) => ReevComposerView(
              composerKey: composerKey,
              labels: composerLabels(r),
              onAttach: () =>
                  pickComposerAttachment(context, ref, composerKey),
              onClientAction: (a) => handleClientAction(a),
              onManageModels: onManageModels ?? () => openModelSetup(context),
              onSent: onSent,
              accessControl: accessControl,
              cardStyle: Theme.of(context).brightness == Brightness.dark
                  ? const ReevComposerCardStyle(
                      fill: kHomeDarkCard,
                      radius: kHomeCardRadius,
                      innerFill: Color(0xFF121212),
                      innerBorder: Color(0xFF242424),
                      innerTopRadius: 16,
                      innerPadding: EdgeInsetsDirectional.fromSTEB(5.5, 7.4, 5.5, 6),
                      fieldFontSize: 13,
                      fieldLineHeight: 20 / 13,
                      hintColor: Color(0xFF666666),
                      fieldInset: 2.8,
                      fieldToToolbar: 5.3,
                      sendDiameter: 41.3,
                      sendFill: Color(0xFF898989),
                      sendIconColor: Color(0xFF070707),
                      sendActiveFill: Color(0xFFFFFFFF),
                      sendActiveIconColor: Color(0xFF000000),
                      sendIconSize: 22,
                      plusSize: 20,
                      toolbarTextColor: Color(0xFFF8F8F8),
                      toolbarDimColor: Color(0xFF8D8D8D),
                      toolbarFontSize: 14,
                    )
                  : null,
            // Original mobile home: the project/folder selector is the
            // composer card's header row (design-kit header slot).
            header: onBrowseFolder == null
                ? null
                : Padding(
                    padding: const EdgeInsetsDirectional.only(start: 19, end: 16),
                    child: Semantics(
                      button: true,
                      label: r.directoryBrowserTitle,
                      child: InkWell(
                        key: const ValueKey('home.browseFolder'),
                        onTap: onBrowseFolder,
                        // Plain full-width row, no border (old app): folder icon,
                        // label, chevron. Zone 1 is 55.3pt tall (spec).
                        child: SizedBox(
                          height: kHomeProjectZone,
                          child: Row(
                            children: [
                              Icon(Icons.folder_outlined,
                                  size: 16,
                                  color: dark
                                      ? const Color(0xFF8E8E8E)
                                      : colors.foregroundSubtle),
                              const SizedBox(width: 7),
                              Flexible(
                                child: Text(
                                  workspaceLabel ?? r.directoryBrowserTitle,
                                  maxLines: 1,
                                  overflow: TextOverflow.ellipsis,
                                  style: context.typography.sm.copyWith(
                                      fontSize: 13.3,
                                      color: dark
                                          ? const Color(0xFFF0F0F0)
                                          : colors.foreground),
                                ),
                              ),
                              const SizedBox(width: 4),
                              Icon(Icons.expand_more,
                                  size: 16,
                                  color: dark
                                      ? const Color(0xFF7F7F7F)
                                      : colors.foregroundSubtle),
                              const Spacer(),
                            ],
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

/// Original ConversationDraftSuggestedPrompts: horizontally scrolling
/// suggestion chips under the draft composer. Chips 1-3 replace the draft
/// text via the composer insert bus (reference replacePlainPrompt); the
/// idle-task chip opens automations (reference onOpenAutomations('idle')).
class _SuggestionChips extends ConsumerWidget {
  const _SuggestionChips({this.onOpenAutomations});
  final VoidCallback? onOpenAutomations;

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
        key: const ValueKey('home.suggestions'),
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
                  _SuggestionChip(icon: icon, label: label, onTap: onTap),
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

class _SuggestionChip extends StatelessWidget {
  const _SuggestionChip({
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
        key: ValueKey('home.suggestion.$label'),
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

/// Composer labels from reev_l10n (composer v3).
/// Phone shell:
/// newTask uses the short mobile placeholder.
ComposerLabels composerLabels(
  ReevL10n r, {
  ComposerHintKind hint = ComposerHintKind.newTask,
}) => composerLabelsFrom(r, hint: hint, mobile: true);

/// Shown in place of the hero while the workspace list loads, is empty, or
/// failed. Retry and disconnect keep 44px hit areas.
class HomeStatus extends StatelessWidget {
  const HomeStatus({
    super.key,
    required this.loading,
    required this.empty,
    required this.onRetry,
    required this.onDisconnect,
  });
  final bool loading;
  final bool empty;
  final VoidCallback onRetry;
  final VoidCallback onDisconnect;

  @override
  Widget build(BuildContext context) {
    final l = ScreensL10n.of(context);
    final text = loading
        ? l.homeWorkspacesLoading
        : empty
        ? l.homeWorkspacesEmpty
        : l.homeWorkspacesFailed;
    final top = MediaQuery.viewPaddingOf(context).top + 56;
    return ColoredBox(
      color: context.colors.background,
      child: Padding(
        padding: EdgeInsets.fromLTRB(24, top + 120, 24, 24),
        child: Column(
          children: [
            Semantics(
              liveRegion: true,
              child: Text(
                text,
                textAlign: TextAlign.center,
                style: Theme.of(context).textTheme.bodyLarge,
              ),
            ),
            const SizedBox(height: 16),
            if (!loading)
              TextButton(
                key: const ValueKey('home.retry'),
                style: TextButton.styleFrom(minimumSize: const Size(48, 48)),
                onPressed: onRetry,
                child: Text(context.r.commonRetry),
              ),
            TextButton(
              key: const ValueKey('home.changeServer'),
              style: TextButton.styleFrom(minimumSize: const Size(48, 48)),
              onPressed: onDisconnect,
              child: Text(l.homeChangeServer),
            ),
          ],
        ),
      ),
    );
  }
}

/// Original ConversationDraftEmptyState: the empty-chat greeting follows the
/// local hour (boundaries 5/9/12/14/18/23) and re-arms at the next boundary.
/// The desktop-only office-mode greeting and font-size clamp don't apply to
/// the phone shell.
class _TimeGreeting extends StatefulWidget {
  const _TimeGreeting({this.clock});
  final DateTime Function()? clock;
  @override
  State<_TimeGreeting> createState() => _TimeGreetingState();
}

class _TimeGreetingState extends State<_TimeGreeting> {
  Timer? _t;

  DateTime get _now => widget.clock?.call() ?? DateTime.now();

  @override
  void initState() {
    super.initState();
    _arm();
  }

  void _arm() {
    _t?.cancel();
    _t = Timer(_delayToNextBoundary(_now), () {
      if (!mounted) return;
      setState(() {});
      _arm();
    });
  }

  @override
  void dispose() {
    _t?.cancel();
    super.dispose();
  }

  static Duration _delayToNextBoundary(DateTime now) {
    const bounds = [5, 9, 12, 14, 18, 23];
    for (final h in bounds) {
      final b = DateTime(now.year, now.month, now.day, h);
      if (b.isAfter(now)) return b.difference(now);
    }
    return DateTime(now.year, now.month, now.day + 1, bounds.first)
        .difference(now);
  }

  @override
  Widget build(BuildContext context) {
    final r = context.r;
    final h = _now.hour;
    final text = h >= 5 && h < 9
        ? r.chatEmptyGreetingMorningEarly
        : h >= 9 && h < 12
            ? r.chatEmptyGreetingMorning
            : h >= 12 && h < 14
                ? r.chatEmptyGreetingNoon
                : h >= 14 && h < 18
                    ? r.chatEmptyGreetingAfternoon
                    : h >= 18 && h < 23
                        ? r.chatEmptyGreetingEvening
                        : r.chatEmptyGreetingLateNight;
    // One line always (old app): long bands scale down instead of wrapping.
    return SizedBox(
      height: kHomeGreetingHeight,
      child: FittedBox(
      fit: BoxFit.scaleDown,
      child: Text(
        text,
        key: const ValueKey('home.greeting'),
        maxLines: 1,
        textAlign: TextAlign.center,
        style: Theme.of(context).textTheme.titleLarge?.copyWith(
            fontSize: 24,
            fontWeight: FontWeight.w500,
            height: kHomeGreetingHeight / 24),
      ),
    ));
  }
}

/// Rebuilds its child when focus enters or leaves the subtree (the composer's
/// field), so the home layout can react to it.
class _FocusBuilder extends StatefulWidget {
  const _FocusBuilder({required this.builder});
  final Widget Function(BuildContext, bool focused) builder;
  @override
  State<_FocusBuilder> createState() => _FocusBuilderState();
}

class _FocusBuilderState extends State<_FocusBuilder> {
  bool _f = false;
  @override
  Widget build(BuildContext context) => Focus(
        canRequestFocus: false,
        skipTraversal: true,
        onFocusChange: (v) => setState(() => _f = v),
        child: widget.builder(context, _f),
      );
}
