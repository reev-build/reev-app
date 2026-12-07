import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:go_router/go_router.dart';
import 'package:reev_state/reev_state.dart';

import '../l10n/app_localization.dart';
import '../router.dart';
import 'approval_card.dart';
import 'pending_approvals.dart';

/// Notifications center (Main 2026-12-02, option b): client-side aggregation
/// over existing signals; no hub feed. v1 source is the workspace's pending
/// interventions (permission requests, elicitations, hook reviews) - the
/// mobile cases that block user flows. Background-task completions and CI
/// failures are follow-ups; a hub notifications feed is a possible later
/// upgrade.
class AppNotification {
  const AppNotification(this.notification, this.taskId);
  final ReevNotification notification;

  /// Owning task/session; tap navigates to it.
  final String? taskId;
}

String _titleOf(Map<String, dynamic> req, List<String> keys) {
  for (final k in keys) {
    final v = req[k];
    if (v is String && v.isNotEmpty) return v;
  }
  return keys.isEmpty ? '' : (req['requestId'] as String? ?? '');
}

final notificationsCenterProvider =
    Provider.family<List<AppNotification>, WorkspaceKey>((ref, ws) {
  final p = ref.watch(pendingInterventionsProvider(ws));
  return [
    for (final e in p.permissions.entries)
      for (final req in e.value)
        AppNotification(
          ReevNotification(
            id: '${req['requestId'] ?? ''}',
            title: _titleOf(req, const ['title', 'toolName', 'tool', 'kind']),
            body: '${req['detail'] ?? req['message'] ?? ''}',
            kind: ReevNotificationKind.approval,
          ),
          e.key,
        ),
    for (final e in p.elicitations.entries)
      for (final req in e.value)
        AppNotification(
          ReevNotification(
            id: '${req['requestId'] ?? ''}',
            title: _titleOf(req, const ['title', 'question']),
            kind: ReevNotificationKind.approval,
          ),
          e.key,
        ),
    for (final r in p.hookReviews)
      AppNotification(
        ReevNotification(
          id: '${r['reviewId'] ?? ''}',
          title: _titleOf(r, const ['title', 'hook', 'event']),
          kind: ReevNotificationKind.approval,
        ),
        r['taskId'] as String?,
      ),
  ];
});

/// Unread badge count for the header bell.
final notificationsCountProvider = Provider.family<int, WorkspaceKey>(
    (ref, ws) => ref.watch(pendingInterventionsProvider(ws)).totalPending);

/// Notifications screen: kit view over [notificationsCenterProvider].
class NotificationsScreen extends ConsumerWidget {
  const NotificationsScreen({super.key, required this.workspace});
  final WorkspaceKey workspace;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final r = context.r;
    final items = ref.watch(notificationsCenterProvider(workspace));
    final approvals = ref.watch(pendingApprovalsProvider);
    return Scaffold(
      backgroundColor: context.colors.background,
      appBar: AppBar(title: Text(r.browserPermissionNotifications)),
      body: SafeArea(
        child: Column(
          children: [
            // Requests waiting for an answer, with the answers the request itself offered. Above the
            // list, because a request with a countdown behind it is the one thing here that expires.
            for (final a in approvals) ApprovalAnswerCard(approval: a),
            Expanded(
              child: ReevNotificationsView(
          state: items.isEmpty ? ReevViewState.empty : ReevViewState.content,
          offlineLabel: r.screensOffline,
          emptyTitle: r.notificationsEmptyTitle,
          errorTitle: r.notificationsErrorTitle,
          retryLabel: r.screensRetry,
          permissionsLabel: r.notificationsPermissions,
          systemLabel: r.notificationsSystem,
          notifications: [for (final i in items) i.notification],
                onOpen: (id) {
                  final hit =
                      items.where((i) => i.notification.id == id).firstOrNull;
                  final task = hit?.taskId;
                  if (task != null && task.isNotEmpty) {
                    context.pushReplacement(Routes.session(task));
                  }
                },
              ),
            ),
          ],
        ),
      ),
    );
  }
}
