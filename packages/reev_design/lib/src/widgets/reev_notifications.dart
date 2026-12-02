import 'package:material_ui/material_ui.dart';

import '../tokens/reev_spacing.dart';
import '../theme/reev_theme.dart';
import '../tokens/reev_legible.dart';
import 'reev_badge.dart';
import 'reev_integrations.dart';
import 'reev_states.dart';
import 'reev_switch.dart';

/// Notifications and permissions center. Spec: docs/SPEC_NOTIFICATIONS.md.

enum ReevNotificationKind { info, approval, warning, failure }

/// One notification in the center.
class ReevNotification {
  const ReevNotification({
    required this.id,
    required this.title,
    this.body = '',
    this.timeLabel = '',
    this.kind = ReevNotificationKind.info,
    this.read = false,
    this.statusLabel,
  });
  final String id;
  final String title;
  final String body;

  /// Localized relative time ("2m ago").
  final String timeLabel;
  final ReevNotificationKind kind;
  final bool read;

  /// Localized spoken status ("Unread, needs approval"). Unread and kind are
  /// otherwise only a dot and an icon color.
  final String? statusLabel;
}

/// Notification list: icon by kind (never color alone), title, 2-line body,
/// relative time; unread rows carry an accent dot and stronger title. Taps
/// mark as read via [onOpen].
class ReevNotificationList extends StatelessWidget {
  const ReevNotificationList({
    super.key,
    required this.notifications,
    this.onOpen,
  });

  final List<ReevNotification> notifications;
  final ValueChanged<String>? onOpen;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final typography = context.typography;
    return Column(
      children: [
        for (var i = 0; i < notifications.length; i++) ...[
          if (i > 0) Divider(height: 1, color: colors.border),
          Builder(
            builder: (context) {
              final n = notifications[i];
              final (icon, tint) = switch (n.kind) {
                ReevNotificationKind.info => (
                  Icons.info_outline,
                  colors.foregroundSubtle,
                ),
                // zaiLight accent is a fill (#EBF4FF), invisible as an icon;
                // iconBlue reads in both themes.
                ReevNotificationKind.approval => (
                  Icons.shield_outlined,
                  colors.iconBlue,
                ),
                // The light-theme warning token is about 2.5:1 on the page;
                // correct to WCAG non-text 3:1.
                ReevNotificationKind.warning => (
                  Icons.warning_amber_rounded,
                  reevLegibleOn(
                    colors.warning,
                    colors.background,
                    colors.foreground,
                    min: 3.0,
                  ),
                ),
                ReevNotificationKind.failure => (
                  Icons.error_outline,
                  colors.destructive,
                ),
              };
              return Semantics(
                button: true,
                excludeSemantics: true,
                label: [
                  if (n.statusLabel != null) n.statusLabel!,
                  n.title,
                  if (n.body.isNotEmpty) n.body,
                  if (n.timeLabel.isNotEmpty) n.timeLabel,
                ].join('. '),
                onTap: onOpen == null ? null : () => onOpen!(n.id),
                child: InkWell(
                  onTap: onOpen == null ? null : () => onOpen!(n.id),
                  child: ConstrainedBox(
                    constraints: const BoxConstraints(
                      minHeight: ReevSpacing.minTouchTarget,
                    ),
                    child: Padding(
                      padding: const EdgeInsetsDirectional.symmetric(
                        vertical: ReevSpacing.s2,
                      ),
                      child: Row(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Icon(icon, size: 18, color: tint),
                          const SizedBox(width: ReevSpacing.s2),
                          Expanded(
                            child: Column(
                              crossAxisAlignment: CrossAxisAlignment.start,
                              children: [
                                Text(
                                  n.title,
                                  maxLines: 2,
                                  overflow: TextOverflow.ellipsis,
                                  style: typography.base.copyWith(
                                    fontWeight: n.read
                                        ? FontWeight.w400
                                        : FontWeight.w600,
                                  ),
                                ),
                                if (n.body.isNotEmpty)
                                  Text(
                                    n.body,
                                    maxLines: 2,
                                    overflow: TextOverflow.ellipsis,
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
                          const SizedBox(width: ReevSpacing.s2),
                          Column(
                            crossAxisAlignment: CrossAxisAlignment.end,
                            children: [
                              if (!n.read)
                                Container(
                                  width: 8,
                                  height: 8,
                                  margin: const EdgeInsetsDirectional.only(
                                    bottom: ReevSpacing.s1,
                                  ),
                                  decoration: BoxDecoration(
                                    color: colors.iconBlue,
                                    shape: BoxShape.circle,
                                  ),
                                ),
                              if (n.timeLabel.isNotEmpty)
                                Text(
                                  n.timeLabel,
                                  style: typography.x2s.copyWith(
                                    color: reevLegibleText(
                                      colors.foregroundSubtlest,
                                      colors.background,
                                      colors.foreground,
                                    ),
                                  ),
                                ),
                            ],
                          ),
                        ],
                      ),
                    ),
                  ),
                ),
              );
            },
          ),
        ],
      ],
    );
  }
}

/// One runtime permission the app or an agent asks for.
class ReevPermission {
  const ReevPermission({
    required this.id,
    required this.name,
    this.description = '',
    this.granted = false,
    this.revokable = true,
  });
  final String id;
  final String name;
  final String description;
  final bool granted;

  /// False for permissions the OS owns; the switch is then disabled and a
  /// "System" badge explains why.
  final bool revokable;
}

/// Permission list: name, description, granted switch; system-owned
/// permissions show a badge and a disabled switch instead of pretending to
/// be toggleable.
class ReevPermissionList extends StatelessWidget {
  const ReevPermissionList({
    super.key,
    required this.permissions,
    required this.systemLabel,
    this.onToggle,
  });

  final List<ReevPermission> permissions;

  /// Badge for OS-owned permissions (ScreensL10n.notificationsSystem).
  final String systemLabel;
  final ValueChanged<String>? onToggle;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final typography = context.typography;
    return Column(
      children: [
        for (var i = 0; i < permissions.length; i++) ...[
          if (i > 0) Divider(height: 1, color: colors.border),
          Builder(
            builder: (context) {
              final p = permissions[i];
              return ConstrainedBox(
                constraints: const BoxConstraints(
                  minHeight: ReevSpacing.minTouchTarget,
                ),
                child: Row(
                  children: [
                    Expanded(
                      child: Padding(
                        padding: const EdgeInsetsDirectional.symmetric(
                          vertical: ReevSpacing.s2,
                        ),
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Text(
                              p.name,
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: typography.base,
                            ),
                            if (p.description.isNotEmpty)
                              Text(
                                p.description,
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
                    if (!p.revokable)
                      ReevBadge(
                        status: ReevBadgeStatus.idle,
                        label: systemLabel,
                      ),
                    const SizedBox(width: ReevSpacing.s2),
                    ReevSwitch(
                      value: p.granted,
                      semanticLabel: p.name,
                      onChanged: !p.revokable || onToggle == null
                          ? null
                          : (_) => onToggle!(p.id),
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

/// Notifications + permissions screen. Section labels localized by caller.
class ReevNotificationsView extends StatelessWidget {
  const ReevNotificationsView({
    super.key,
    required this.state,
    required this.offlineLabel,
    required this.emptyTitle,
    required this.errorTitle,
    required this.retryLabel,
    required this.permissionsLabel,
    required this.systemLabel,
    this.offline = false,
    this.notifications = const [],
    this.permissions = const [],
    this.onOpen,
    this.onTogglePermission,
    this.onRetry,
  });

  final ReevViewState state;
  final bool offline;

  /// ReevOfflineBanner text (ScreensL10n.screensOffline).
  final String offlineLabel;
  final List<ReevNotification> notifications;
  final List<ReevPermission> permissions;
  final ValueChanged<String>? onOpen;
  final ValueChanged<String>? onTogglePermission;
  final VoidCallback? onRetry;

  /// Empty title (ScreensL10n.notificationsEmptyTitle).
  final String emptyTitle;

  /// Error title (ScreensL10n.notificationsErrorTitle).
  final String errorTitle;

  /// Retry label (ScreensL10n.screensRetry).
  final String retryLabel;

  /// Section header (ScreensL10n.notificationsPermissions).
  final String permissionsLabel;

  /// OS-owned permission badge (ScreensL10n.notificationsSystem).
  final String systemLabel;

  @override
  Widget build(BuildContext context) {
    final typography = context.typography;
    final colors = context.colors;
    return ReevManagerView(
      state: state,
      offline: offline,
      offlineLabel: offlineLabel,
      emptyIcon: Icons.notifications_none_rounded,
      emptyTitle: emptyTitle,
      errorTitle: errorTitle,
      retryLabel: retryLabel,
      onRetry: onRetry,
      content: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          ReevNotificationList(notifications: notifications, onOpen: onOpen),
          if (permissions.isNotEmpty) ...[
            const SizedBox(height: ReevSpacing.s6),
            Semantics(
              header: true,
              child: Text(
                permissionsLabel,
                style: typography.caption.copyWith(
                  color: reevLegibleText(
                    colors.foregroundSubtle,
                    colors.background,
                    colors.foreground,
                  ),
                ),
              ),
            ),
            const SizedBox(height: ReevSpacing.s2),
            ReevPermissionList(
              permissions: permissions,
              systemLabel: systemLabel,
              onToggle: onTogglePermission,
            ),
          ],
        ],
      ),
    );
  }
}
