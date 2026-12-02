import 'package:material_ui/material_ui.dart';

import '../tokens/reev_spacing.dart';
import '../theme/reev_theme.dart';
import '../tokens/reev_legible.dart';
import 'reev_badge.dart';
import 'reev_feedback.dart';
import 'reev_panda.dart';
import 'reev_states.dart';
import 'reev_switch.dart';

/// Hooks, skills and MCP server manager screens.
/// Specs: docs/SPEC_HOOKS.md, SPEC_SKILLS.md, SPEC_MCP.md.

/// One lifecycle hook (pre/post tool, session start...).
class ReevHook {
  const ReevHook({
    required this.id,
    required this.event,
    required this.command,
    this.enabled = true,
  });
  final String id;

  /// Hook event name ("PreToolUse"), localized by the caller.
  final String event;

  /// The command that runs; mono, always LTR.
  final String command;
  final bool enabled;
}

/// Hook list: event + command per row, enable switch, edit on tap.
class ReevHookList extends StatelessWidget {
  const ReevHookList({
    super.key,
    required this.hooks,
    required this.editLabel,
    this.onToggle,
    this.onEdit,
  });

  final List<ReevHook> hooks;
  final ValueChanged<String>? onToggle;
  final ValueChanged<String>? onEdit;
  final String editLabel;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final typography = context.typography;
    return Column(
      children: [
        for (var i = 0; i < hooks.length; i++) ...[
          if (i > 0) Divider(height: 1, color: colors.border),
          Builder(
            builder: (context) {
              final h = hooks[i];
              return ConstrainedBox(
                constraints: const BoxConstraints(
                  minHeight: ReevSpacing.minTouchTarget,
                ),
                child: Row(
                  children: [
                    Expanded(
                      child: InkWell(
                        onTap: onEdit == null ? null : () => onEdit!(h.id),
                        child: Padding(
                          padding: const EdgeInsetsDirectional.symmetric(
                            vertical: ReevSpacing.s2,
                          ),
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Text(
                                h.event,
                                maxLines: 1,
                                overflow: TextOverflow.ellipsis,
                                style: typography.base.copyWith(
                                  color: h.enabled
                                      ? colors.foreground
                                      : reevLegibleText(
                                          colors.foregroundSubtle,
                                          colors.background,
                                          colors.foreground,
                                        ),
                                ),
                              ),
                              Text(
                                h.command,
                                maxLines: 1,
                                overflow: TextOverflow.ellipsis,
                                textDirection: TextDirection.ltr,
                                style: typography.monoBase.copyWith(
                                  color: reevLegibleText(
                                    colors.foregroundSubtlest,
                                    colors.background,
                                    colors.foreground,
                                  ),
                                  fontSize: 11,
                                ),
                              ),
                            ],
                          ),
                        ),
                      ),
                    ),
                    Semantics(
                      button: true,
                      excludeSemantics: true,
                      label: '$editLabel, ${h.event}',
                      onTap: onEdit == null ? null : () => onEdit!(h.id),
                      child: IconButton(
                        tooltip: editLabel,
                        constraints: const BoxConstraints(
                          minWidth: ReevSpacing.minTouchTarget,
                          minHeight: ReevSpacing.minTouchTarget,
                        ),
                        icon: Icon(
                          Icons.edit_outlined,
                          size: 18,
                          color: colors.foregroundSubtle,
                        ),
                        onPressed: onEdit == null ? null : () => onEdit!(h.id),
                      ),
                    ),
                    ReevSwitch(
                      value: h.enabled,
                      semanticLabel: h.event,
                      onChanged: onToggle == null
                          ? null
                          : (_) => onToggle!(h.id),
                    ),
                  ],
                ),
              );
            },
          ),
        ],
      ],
    );
  }
}

/// One installed skill.
class ReevSkill {
  const ReevSkill({
    required this.id,
    required this.name,
    this.description = '',
    this.source = '',
    this.enabled = true,
  });
  final String id;
  final String name;
  final String description;

  /// Where it came from ("bundled", "user", a URL). Shown as a badge.
  final String source;
  final bool enabled;
}

/// Skill list: name, 2-line description, source badge, enable switch.
class ReevSkillList extends StatelessWidget {
  const ReevSkillList({super.key, required this.skills, this.onToggle});

  final List<ReevSkill> skills;
  final ValueChanged<String>? onToggle;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final typography = context.typography;
    return Column(
      children: [
        for (var i = 0; i < skills.length; i++) ...[
          if (i > 0) Divider(height: 1, color: colors.border),
          Builder(
            builder: (context) {
              final s = skills[i];
              return ConstrainedBox(
                constraints: const BoxConstraints(
                  minHeight: ReevSpacing.minTouchTarget,
                ),
                child: Row(
                  children: [
                    Icon(
                      Icons.bolt_outlined,
                      size: 18,
                      color: colors.foregroundSubtle,
                    ),
                    const SizedBox(width: ReevSpacing.s2),
                    Expanded(
                      child: Padding(
                        padding: const EdgeInsetsDirectional.symmetric(
                          vertical: ReevSpacing.s2,
                        ),
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Text(
                              s.name,
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: typography.base.copyWith(
                                color: s.enabled
                                    ? colors.foreground
                                    : reevLegibleText(
                                        colors.foregroundSubtle,
                                        colors.background,
                                        colors.foreground,
                                      ),
                              ),
                            ),
                            if (s.description.isNotEmpty)
                              Text(
                                s.description,
                                maxLines: 2,
                                overflow: TextOverflow.ellipsis,
                                style: typography.xs.copyWith(
                                  color: reevLegibleText(
                                    colors.foregroundSubtlest,
                                    colors.background,
                                    colors.foreground,
                                  ),
                                ),
                              ),
                          ],
                        ),
                      ),
                    ),
                    if (s.source.isNotEmpty)
                      ReevBadge(status: ReevBadgeStatus.idle, label: s.source),
                    const SizedBox(width: ReevSpacing.s2),
                    ReevSwitch(
                      value: s.enabled,
                      semanticLabel: s.name,
                      onChanged: onToggle == null
                          ? null
                          : (_) => onToggle!(s.id),
                    ),
                  ],
                ),
              );
            },
          ),
        ],
      ],
    );
  }
}

enum ReevMcpStatus { connected, connecting, failed, disconnected }

/// One MCP server entry.
class ReevMcpServer {
  const ReevMcpServer({
    required this.id,
    required this.name,
    required this.url,
    this.status = ReevMcpStatus.disconnected,
    this.toolsCount = 0,
    this.toolsCountLabel = '',
  });
  final String id;
  final String name;

  /// Server URL or command; mono, always LTR.
  final String url;
  final ReevMcpStatus status;
  final int toolsCount;

  /// Localized count line ("12 tools"), formatted by the caller with
  /// ScreensL10n.integrationsToolsCount so plurals are right.
  final String toolsCountLabel;
}

/// Localized MCP status badge text (ScreensL10n integrationsConnected/
/// Connecting/Failed/Disconnected).
typedef ReevMcpStatusLabels = ({
  String connected,
  String connecting,
  String failed,
  String disconnected,
});

/// MCP server list: name, URL, status badge, tools count, connect or
/// disconnect affordance. Rows min 44; actions 44 hit areas.
class ReevMcpServerList extends StatelessWidget {
  const ReevMcpServerList({
    super.key,
    required this.servers,
    required this.statusLabels,
    required this.connectLabel,
    required this.disconnectTooltip,
    this.onConnect,
    this.onDisconnect,
  });

  final List<ReevMcpServer> servers;
  final ReevMcpStatusLabels statusLabels;
  final ValueChanged<String>? onConnect;
  final ValueChanged<String>? onDisconnect;

  /// Connect tooltip (ScreensL10n.integrationsConnect).
  final String connectLabel;

  /// Disconnect tooltip (ScreensL10n.integrationsDisconnect).
  final String disconnectTooltip;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final typography = context.typography;
    return Column(
      children: [
        for (var i = 0; i < servers.length; i++) ...[
          if (i > 0) Divider(height: 1, color: colors.border),
          Builder(
            builder: (context) {
              final s = servers[i];
              final sl = statusLabels;
              final (badge, badgeLabel) = switch (s.status) {
                ReevMcpStatus.connected => (
                  ReevBadgeStatus.success,
                  sl.connected,
                ),
                ReevMcpStatus.connecting => (
                  ReevBadgeStatus.progress,
                  sl.connecting,
                ),
                ReevMcpStatus.failed => (
                  ReevBadgeStatus.destructive,
                  sl.failed,
                ),
                ReevMcpStatus.disconnected => (
                  ReevBadgeStatus.idle,
                  sl.disconnected,
                ),
              };
              final connected = s.status == ReevMcpStatus.connected;
              return ConstrainedBox(
                constraints: const BoxConstraints(
                  minHeight: ReevSpacing.minTouchTarget,
                ),
                child: Row(
                  children: [
                    Icon(
                      Icons.dns_outlined,
                      size: 18,
                      color: colors.foregroundSubtle,
                    ),
                    const SizedBox(width: ReevSpacing.s2),
                    Expanded(
                      child: Padding(
                        padding: const EdgeInsetsDirectional.symmetric(
                          vertical: ReevSpacing.s2,
                        ),
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Text(
                              s.name,
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: typography.base,
                            ),
                            Text(
                              s.url,
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              textDirection: TextDirection.ltr,
                              style: typography.monoBase.copyWith(
                                color: reevLegibleText(
                                  colors.foregroundSubtlest,
                                  colors.background,
                                  colors.foreground,
                                ),
                                fontSize: 11,
                              ),
                            ),
                            if (connected && s.toolsCountLabel.isNotEmpty)
                              Text(
                                s.toolsCountLabel,
                                style: typography.xs.copyWith(
                                  color: reevLegibleText(
                                    colors.foregroundSubtle,
                                    colors.background,
                                    colors.foreground,
                                  ),
                                ),
                              ),
                          ],
                        ),
                      ),
                    ),
                    ReevBadge(status: badge, label: badgeLabel),
                    if (connected || s.status == ReevMcpStatus.connecting)
                      Semantics(
                        button: true,
                        excludeSemantics: true,
                        label: '$disconnectTooltip, ${s.name}',
                        onTap: onDisconnect == null
                            ? null
                            : () => onDisconnect!(s.id),
                        child: IconButton(
                          tooltip: disconnectTooltip,
                          constraints: const BoxConstraints(
                            minWidth: ReevSpacing.minTouchTarget,
                            minHeight: ReevSpacing.minTouchTarget,
                          ),
                          icon: Icon(
                            Icons.link_off_outlined,
                            size: 18,
                            color: colors.foregroundSubtle,
                          ),
                          onPressed: onDisconnect == null
                              ? null
                              : () => onDisconnect!(s.id),
                        ),
                      )
                    else
                      Semantics(
                        button: true,
                        excludeSemantics: true,
                        label: '$connectLabel, ${s.name}',
                        onTap: onConnect == null
                            ? null
                            : () => onConnect!(s.id),
                        child: IconButton(
                          tooltip: connectLabel,
                          constraints: const BoxConstraints(
                            minWidth: ReevSpacing.minTouchTarget,
                            minHeight: ReevSpacing.minTouchTarget,
                          ),
                          icon: Icon(
                            Icons.link_outlined,
                            size: 18,
                            color: reevAccentOn(colors, colors.background),
                          ),
                          onPressed: onConnect == null
                              ? null
                              : () => onConnect!(s.id),
                        ),
                      ),
                  ],
                ),
              );
            },
          ),
        ],
      ],
    );
  }
}

/// Generic manager screen wrapper: one of the three lists with states.
class ReevManagerView extends StatelessWidget {
  const ReevManagerView({
    super.key,
    required this.state,
    required this.content,
    required this.offlineLabel,
    required this.emptyTitle,
    required this.errorTitle,
    required this.retryLabel,
    this.offline = false,
    this.emptyIcon = Icons.extension_outlined,
    this.onRetry,
  });

  final ReevViewState state;
  final Widget content;
  final bool offline;

  /// ReevOfflineBanner text (ScreensL10n.screensOffline).
  final String offlineLabel;

  /// Empty-state title (ScreensL10n.integrationsEmptyTitle).
  final String emptyTitle;
  final IconData emptyIcon;

  /// Error title (ScreensL10n.integrationsErrorTitle).
  final String errorTitle;

  /// Retry button label (ScreensL10n.screensRetry).
  final String retryLabel;
  final VoidCallback? onRetry;

  @override
  Widget build(BuildContext context) {
    return ReevStateView(
      state: state,
      empty: ReevEmptyState(
        icon: emptyIcon,
        illustration: const ReevPanda(breathing: true),
        title: emptyTitle,
      ),
      error: ReevErrorState(
        title: errorTitle,
        retryLabel: retryLabel,
        onRetry: onRetry,
      ),
      content: ListView(
        padding: const EdgeInsetsDirectional.all(ReevSpacing.s4),
        children: [
          if (offline) ...[
            ReevOfflineBanner(label: offlineLabel),
            const SizedBox(height: ReevSpacing.s4),
          ],
          content,
        ],
      ),
    );
  }
}
