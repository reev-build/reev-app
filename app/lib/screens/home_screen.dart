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
    final top = MediaQuery.viewPaddingOf(context).top + 56;
    return ColoredBox(
      color: colors.background,
      // Empty-chat layout: the composer sits at the bottom like the chat
      // state; the greeting is centred in the free space above it. Scrolls when
      // the keyboard or 2.0x text leaves too little room.
      child: CustomScrollView(
        key: const ValueKey('home.scroll'),
        slivers: [
          SliverFillRemaining(
            hasScrollBody: false,
            child: Padding(
              padding: EdgeInsetsDirectional.fromSTEB(
                16,
                top,
                16,
                16 + MediaQuery.viewPaddingOf(context).bottom,
              ),
              child: Column(
                children: [
                  const Spacer(),
                  _TimeGreeting(clock: greetingClock),
                  const Spacer(),
                  const SizedBox(height: 16),
                  _composer(context, r, colors),
                  // Original: suggested prompts sit below the composer
                  // (mt-6) in the draft/empty state.
                  const SizedBox(height: 24),
                  _SuggestionChips(onOpenAutomations: onOpenAutomations),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }

  Widget _composer(BuildContext context, ReevL10n r, ReevColors colors) {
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
            // Original mobile home: the project/folder selector is the
            // composer card's header row (design-kit header slot).
            header: onBrowseFolder == null
                ? null
                : Align(
                    alignment: AlignmentDirectional.centerStart,
                    child: Semantics(
                      button: true,
                      label: r.directoryBrowserTitle,
                      child: InkWell(
                        key: const ValueKey('home.browseFolder'),
                        borderRadius: context.shape.lgRadius,
                        onTap: onBrowseFolder,
                        child: Container(
                          constraints: const BoxConstraints(minHeight: 48),
                          padding: const EdgeInsetsDirectional.symmetric(
                            horizontal: 12,
                            vertical: 6,
                          ),
                          decoration: BoxDecoration(
                            borderRadius: context.shape.lgRadius,
                            border: Border.all(color: colors.border),
                          ),
                          child: Row(
                            mainAxisSize: MainAxisSize.min,
                            children: [
                              Icon(
                                Icons.folder_outlined,
                                size: 18,
                                color: colors.foregroundSubtle,
                              ),
                              const SizedBox(width: 8),
                              Flexible(
                                child: Text(
                                  workspaceLabel ?? r.directoryBrowserTitle,
                                  maxLines: 1,
                                  overflow: TextOverflow.ellipsis,
                                  style: context.typography.sm.copyWith(
                                    color: colors.foreground,
                                  ),
                                ),
                              ),
                              const SizedBox(width: 4),
                              Icon(
                                Icons.chevron_right,
                                size: 16,
                                color: colors.foregroundSubtle,
                              ),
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
    return SingleChildScrollView(
      key: const ValueKey('home.suggestions'),
      scrollDirection: Axis.horizontal,
      child: Row(
        children: [
          for (final (icon, label, onTap) in items) ...[
            _SuggestionChip(icon: icon, label: label, onTap: onTap),
            if (icon != items.last.$1) const SizedBox(width: 8),
          ],
        ],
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
    return Semantics(
      button: true,
      label: label,
      child: InkWell(
        key: ValueKey('home.suggestion.$label'),
        borderRadius: context.shape.lgRadius,
        onTap: onTap,
        child: Container(
          constraints: const BoxConstraints(minHeight: 48),
          padding: const EdgeInsetsDirectional.symmetric(
            horizontal: 12,
            vertical: 6,
          ),
          decoration: BoxDecoration(
            borderRadius: context.shape.lgRadius,
            border: Border.all(color: colors.border),
          ),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              Icon(icon, size: 18, color: colors.foregroundSubtle),
              const SizedBox(width: 8),
              Text(
                label,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: context.typography.sm.copyWith(
                  color: colors.foreground,
                ),
              ),
            ],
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
    return Text(
      text,
      key: const ValueKey('home.greeting'),
      textAlign: TextAlign.center,
      style: Theme.of(context).textTheme.titleLarge,
    );
  }
}
