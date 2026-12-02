import 'package:material_ui/material_ui.dart';

import '../theme/reev_theme.dart';
import '../tokens/reev_bidi.dart';
import '../tokens/reev_legible.dart';
import '../tokens/reev_spacing.dart';
import 'reev_badge.dart';
import 'reev_button.dart';
import 'reev_feedback.dart';
import 'reev_glass.dart';
import 'reev_motion_widgets.dart';
import 'reev_states.dart';

/// Side-pane host for plugin / MCP app UIs (design only). The shell passes the
/// sandboxed webview as [ReevPluginPane.content]; this widget owns the chrome
/// (title, source, sandbox badge, refresh / expand / close) and the states
/// around it: loading, needs install, error, empty. Every string is a required
/// caller-fed label (ScreensL10n). Technical details (package names, origins,
/// CSP errors) are deliberately not shown.

enum ReevPluginPaneState { loading, needsInstall, error, empty, ready }

class ReevPluginPaneLabels {
  const ReevPluginPaneLabels({
    required this.refreshLabel,
    required this.expandLabel,
    required this.collapseLabel,
    required this.closeLabel,
    required this.sandboxLabel,
    required this.loadingTitle,
    required this.progressLabel,
    required this.installTitle,
    required this.installBody,
    required this.installAction,
    required this.installingLabel,
    required this.errorTitle,
    required this.retryLabel,
    required this.emptyTitle,
  });
  final String refreshLabel;
  final String expandLabel;
  final String collapseLabel;
  final String closeLabel;

  /// Badge text for the sandbox ("Sandboxed").
  final String sandboxLabel;
  final String loadingTitle;
  final String progressLabel;
  final String installTitle;
  final String installBody;

  /// "تثبيت".
  final String installAction;
  final String installingLabel;
  final String errorTitle;
  final String retryLabel;
  final String emptyTitle;
}

class ReevPluginPane extends StatelessWidget {
  const ReevPluginPane({
    super.key,
    required this.state,
    required this.labels,
    required this.title,
    this.sourceLabel,
    this.icon = Icons.extension_outlined,
    this.expanded = false,
    this.content,
    this.installSummary,
    this.installing = false,
    this.installProgress,
    this.errorBody,
    this.emptyBody,
    this.onRefresh,
    this.onToggleExpand,
    this.onClose,
    this.onInstall,
    this.onRetry,
  });
  final ReevPluginPaneState state;
  final ReevPluginPaneLabels labels;

  /// Plugin app title (wraps; direction follows its first strong letter).
  final String title;

  /// "From {plugin}" line, localized by the caller.
  final String? sourceLabel;

  final IconData icon;

  /// The pane is currently expanded (wide); flips the expand control.
  final bool expanded;

  /// The sandboxed webview, shown when [state] is ready.
  final Widget? content;

  /// Friendly one-line summary of the download, pre-formatted by the caller
  /// ("3 packages, 2.6 MB"). Raw package names and versions are not shown.
  final String? installSummary;
  final bool installing;

  /// 0..1 install progress when known; null = indeterminate.
  final double? installProgress;
  final String? errorBody;
  final String? emptyBody;
  final VoidCallback? onRefresh;
  final VoidCallback? onToggleExpand;
  final VoidCallback? onClose;
  final VoidCallback? onInstall;
  final VoidCallback? onRetry;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return ColoredBox(
      color: colors.background,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          _chrome(context),
          Divider(height: 1, thickness: 1, color: colors.border),
          Expanded(child: _body(context)),
        ],
      ),
    );
  }

  Widget _iconButton(
    BuildContext context, {
    required IconData icon,
    required String label,
    required VoidCallback? onTap,
  }) {
    final colors = context.colors;
    return Tooltip(
      message: label,
      child: Semantics(
        button: true,
        enabled: onTap != null,
        label: label,
        onTap: onTap,
        excludeSemantics: true,
        child: InkResponse(
          onTap: onTap == null
              ? null
              : () {
                  ReevHaptics.fire(ReevHapticKind.light);
                  onTap();
                },
          radius: 24,
          child: SizedBox(
            width: ReevSpacing.minTouchTarget,
            height: ReevSpacing.minTouchTarget,
            child: Icon(
              icon,
              size: 20,
              color: onTap == null
                  ? colors.foregroundSubtle.withValues(alpha: 0.5)
                  : colors.foreground,
            ),
          ),
        ),
      ),
    );
  }

  Widget _chrome(BuildContext context) {
    final colors = context.colors;
    final type = context.typography;
    final muted = reevLegibleText(
      colors.foregroundSubtle,
      colors.background,
      colors.foreground,
    );
    final controls = [
      _iconButton(
        context,
        icon: Icons.refresh,
        label: labels.refreshLabel,
        onTap: state == ReevPluginPaneState.loading ? null : onRefresh,
      ),
      _iconButton(
        context,
        icon: expanded ? Icons.close_fullscreen : Icons.open_in_full,
        label: expanded ? labels.collapseLabel : labels.expandLabel,
        onTap: onToggleExpand,
      ),
      _iconButton(
        context,
        icon: Icons.close,
        label: labels.closeLabel,
        onTap: onClose,
      ),
    ];
    // Controls share the title row when there is room; at large text scale or
    // narrow widths they drop to their own row so the title keeps its width.
    final inline =
        MediaQuery.textScalerOf(context).scale(1) <= 1.3 &&
        MediaQuery.sizeOf(context).width >= 360;
    return Padding(
      padding: const EdgeInsetsDirectional.only(
        start: ReevSpacing.s4,
        end: ReevSpacing.s1,
        top: ReevSpacing.s2,
        bottom: ReevSpacing.s2,
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          // Title wraps on its own line(s); the controls sit in the row below
          // so a long Arabic title never fights the three buttons for width.
          Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Padding(
                padding: const EdgeInsetsDirectional.only(
                  top: ReevSpacing.s1,
                  end: ReevSpacing.s2,
                ),
                child: Icon(icon, size: 20, color: colors.brand),
              ),
              Expanded(
                child: Padding(
                  padding: const EdgeInsetsDirectional.only(
                    top: ReevSpacing.s1,
                  ),
                  child: Semantics(
                    header: true,
                    child: Text(
                      title,
                      textDirection: firstStrongDirection(title),
                      style: type.base.copyWith(
                        color: colors.foreground,
                        fontWeight: FontWeight.w700,
                      ),
                    ),
                  ),
                ),
              ),
              if (inline) ...controls else controls.last,
            ],
          ),
          Wrap(
            spacing: ReevSpacing.s2,
            runSpacing: ReevSpacing.s1,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: [
              ReevBadge(
                status: ReevBadgeStatus.success,
                label: labels.sandboxLabel,
              ),
              if (sourceLabel != null)
                Text(sourceLabel!, style: type.caption.copyWith(color: muted)),
            ],
          ),
          if (!inline) Row(children: controls.take(2).toList()),
        ],
      ),
    );
  }

  Widget _body(BuildContext context) {
    final reduce = context.motion;
    return AnimatedSwitcher(
      duration: reduce.effective(reduce.fast),
      child: KeyedSubtree(
        key: ValueKey(state),
        child: switch (state) {
          ReevPluginPaneState.loading => _loading(context),
          ReevPluginPaneState.needsInstall => _install(context),
          ReevPluginPaneState.error => ReevErrorState(
            title: labels.errorTitle,
            body: errorBody,
            retryLabel: labels.retryLabel,
            onRetry: onRetry,
          ),
          ReevPluginPaneState.empty => ReevEmptyState(
            icon: icon,
            title: labels.emptyTitle,
            body: emptyBody,
          ),
          ReevPluginPaneState.ready => content ?? const SizedBox.shrink(),
        },
      ),
    );
  }

  Widget _loading(BuildContext context) {
    final type = context.typography;
    final colors = context.colors;
    return Padding(
      padding: const EdgeInsetsDirectional.all(ReevSpacing.s4),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Semantics(
            liveRegion: true,
            label: labels.loadingTitle,
            excludeSemantics: true,
            child: Text(
              labels.loadingTitle,
              style: type.base.copyWith(color: colors.foreground),
            ),
          ),
          const SizedBox(height: ReevSpacing.s3),
          ReevProgress(semanticLabel: labels.progressLabel),
          const SizedBox(height: ReevSpacing.s4),
          const Expanded(child: ReevSkeletonRows()),
        ],
      ),
    );
  }

  Widget _install(BuildContext context) {
    final colors = context.colors;
    final type = context.typography;
    final muted = reevLegibleText(
      colors.foregroundSubtle,
      colors.background,
      colors.foreground,
    );
    return ListView(
      padding: const EdgeInsetsDirectional.all(ReevSpacing.s4),
      children: [
        Center(
          child: Container(
            width: 56,
            height: 56,
            decoration: BoxDecoration(
              shape: BoxShape.circle,
              color: colors.brand.withValues(alpha: 0.14),
            ),
            child: Icon(Icons.download, size: 28, color: colors.brand),
          ),
        ),
        const SizedBox(height: ReevSpacing.s3),
        Semantics(
          header: true,
          child: Text(
            labels.installTitle,
            textAlign: TextAlign.center,
            style: type.lg.copyWith(
              color: colors.foreground,
              fontWeight: FontWeight.w700,
            ),
          ),
        ),
        const SizedBox(height: ReevSpacing.s2),
        Text(
          labels.installBody,
          textAlign: TextAlign.center,
          style: type.base.copyWith(color: muted),
        ),
        if (installSummary != null) ...[
          const SizedBox(height: ReevSpacing.s4),
          ReevFakeGlass(
            borderRadius: context.shape.xlRadius,
            padding: const EdgeInsetsDirectional.symmetric(
              horizontal: ReevSpacing.s3,
              vertical: ReevSpacing.s3,
            ),
            child: Text(
              installSummary!,
              textAlign: TextAlign.center,
              textDirection: firstStrongDirection(installSummary!),
              style: type.base.copyWith(color: colors.foreground),
            ),
          ),
        ],
        const SizedBox(height: ReevSpacing.s4),
        if (installing) ...[
          Semantics(
            liveRegion: true,
            child: Text(
              labels.installingLabel,
              textAlign: TextAlign.center,
              style: type.base.copyWith(color: colors.foreground),
            ),
          ),
          const SizedBox(height: ReevSpacing.s2),
          ReevProgress(
            value: installProgress,
            semanticLabel: labels.installingLabel,
          ),
        ] else
          ReevButton(
            label: labels.installAction,
            expand: true,
            icon: const Icon(Icons.download),
            onPressed: onInstall == null
                ? null
                : () {
                    ReevHaptics.fire(ReevHapticKind.medium);
                    onInstall!();
                  },
          ),
      ],
    );
  }
}
