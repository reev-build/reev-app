import 'dart:async';

import 'package:reev_state/reev_state.dart' as rs;

import 'host_services.dart';
import 'pending_approvals.dart';

/// Hub `notifications` channel client: `host/_subscribe {channels:
/// ["notifications"]}` on start and on every return to ready (the hub drops
/// subscriptions on disconnect). Push events arrive as
/// `host/event {channel:'notifications', event, data}`:
///   runCompleted   {sessionId, phase: completedSuccess|completedInterrupted|error, title}
///   approvalNeeded {sessionId, interactionId, interactionKind, toolName, title, options[]}
///   approvalResolved {sessionId, interactionId}
/// "Running" has no start event: it is control.phase == "running" in session state.
/// Only connected, subscribed clients get these; the JNI notifier callback
/// (HubConfig.notifier -> ReevNotifier) covers the backgrounded/no-websocket
/// case and plugs into the same handlers.
class NotificationsFeed {
  NotificationsFeed({
    required HostRpc rpc,
    required Stream<rs.ReevEvent>? events,
    Stream<rs.ReevConnectionState>? connectionStates,
    this.onRunCompleted,
    this.onApprovalNeeded,
    this.onApprovalResolved,
  }) : _rpc = rpc {
    _eventsSub = events?.listen(_onEvent);
    _stateSub = connectionStates?.listen((s) {
      if (s == rs.ReevConnectionState.ready) unawaited(subscribe());
    });
  }

  final HostRpc _rpc;
  final void Function(RunCompleted e)? onRunCompleted;
  final void Function(ApprovalNeeded e)? onApprovalNeeded;

  /// The request left the host's pending set - answered here, by the notification, or by its timeout.
  /// The row has to go with it, or a tap a minute later is refused (interactionNotPending).
  final void Function(String sessionId, String interactionId)? onApprovalResolved;
  StreamSubscription<rs.ReevEvent>? _eventsSub;
  StreamSubscription<rs.ReevConnectionState>? _stateSub;

  Future<bool> subscribe() async {
    try {
      await _rpc('host/_subscribe', {
        'channels': ['notifications'],
      });
      return true;
    } catch (_) {
      return false;
    }
  }

  void _onEvent(rs.ReevEvent e) {
    if (e.name != 'host/event' || e.payload is! Map) return;
    final p = (e.payload! as Map).cast<String, dynamic>();
    if (p['channel'] != 'notifications') return;
    final d = p['data'];
    if (d is! Map) return;
    final data = d.cast<String, dynamic>();
    switch (p['event']) {
      case 'runCompleted':
        onRunCompleted?.call(RunCompleted(
          sessionId: '${data['sessionId'] ?? ''}',
          phase: '${data['phase'] ?? ''}',
          title: data['title'] as String?,
        ));
      case 'approvalNeeded':
        final id = '${data['interactionId'] ?? ''}';
        if (id.isEmpty) return;
        onApprovalNeeded?.call(ApprovalNeeded(
          sessionId: '${data['sessionId'] ?? ''}',
          interactionId: id,
          interactionKind: data['interactionKind'] as String?,
          toolName: data['toolName'] as String?,
          title: data['title'] as String?,
          options: approvalOptionsFrom(data['options']),
        ));
      case 'approvalResolved':
        final id = '${data['interactionId'] ?? ''}';
        if (id.isEmpty) return;
        onApprovalResolved?.call('${data['sessionId'] ?? ''}', id);
    }
  }

  Future<void> dispose() async {
    await _eventsSub?.cancel();
    await _stateSub?.cancel();
  }
}

class RunCompleted {
  const RunCompleted({required this.sessionId, required this.phase, this.title});
  final String sessionId, phase;
  final String? title;
}

/// The event's own options, as ids and kinds. An entry without both is dropped: an option that cannot
/// be named is one that cannot be answered, and half an id is worse than no button.
List<ApprovalOption> approvalOptionsFrom(Object? raw) {
  if (raw is! List) return const [];
  return [
    for (final o in raw)
      if (o is Map && o['optionId'] is String && (o['optionId'] as String).isNotEmpty && o['kind'] is String)
        ApprovalOption(optionId: o['optionId'] as String, kind: o['kind'] as String)
  ];
}

class ApprovalNeeded {
  const ApprovalNeeded(
      {required this.sessionId,
      required this.interactionId,
      this.interactionKind,
      this.toolName,
      this.title,
      this.options = const []});
  final String sessionId, interactionId;
  final String? interactionKind, toolName, title;

  /// What the request offered. Empty means the host sent none, and the row then has no answer buttons.
  final List<ApprovalOption> options;
}
