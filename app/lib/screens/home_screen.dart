import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';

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
  });
  final ComposerKey composerKey;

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

  @override
  Widget build(BuildContext context) {
    final r = context.r;
    final colors = context.colors;
    final top = MediaQuery.viewPaddingOf(context).top + 56;
    return ColoredBox(
      color: colors.background,
      child: ListView(
        padding: EdgeInsetsDirectional.fromSTEB(16, top + 120, 16, 24),
        children: [
          Text(
            r.chatEmptyGreetingAfternoon,
            textAlign: TextAlign.center,
            style: Theme.of(context).textTheme.titleLarge,
          ),
          const SizedBox(height: 32),
          Consumer(
            builder: (context, ref, _) => ReevComposerView(
              composerKey: composerKey,
              labels: composerLabels(r),
              onAttach: () =>
                  pickComposerAttachment(context, ref, composerKey),
              onClientAction: (a) => handleClientAction(a),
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
    final ar = Localizations.localeOf(context).languageCode == 'ar';
    final text = loading
        ? (ar ? 'جاري تحميل مساحات العمل…' : 'Loading workspaces…')
        : empty
        ? (ar
              ? 'مفيش مساحات عمل على الخادم ده.'
              : 'This server has no workspaces.')
        : (ar ? 'تعذر تحميل مساحات العمل.' : 'Could not load workspaces.');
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
                child: Text(ar ? 'إعادة المحاولة' : 'Retry'),
              ),
            TextButton(
              key: const ValueKey('home.changeServer'),
              style: TextButton.styleFrom(minimumSize: const Size(48, 48)),
              onPressed: onDisconnect,
              child: Text(ar ? 'تغيير الخادم' : 'Change server'),
            ),
          ],
        ),
      ),
    );
  }
}
