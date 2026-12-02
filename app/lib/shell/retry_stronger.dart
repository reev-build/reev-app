import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';

import 'host_services.dart';

/// "Retry with stronger model": re-runs the SAME last user text one turn at the
/// next model tier (session model unchanged). Engine: session/retryStronger
/// {sessionId, target?} -> {turnId, tier}; error `alreadyTopTier` at the top.
/// Reached through the hub's agent-control channel (Main 2026-12-02).
const retryStrongerMethod = 'host/agent-control/retryStronger';

/// Read-only ladder probe: {alreadyTopTier, tier, current}. The button is hidden
/// when alreadyTopTier is true or the call errors (ladder unconfigured).
const nextTierMethod = 'host/agent-control/nextTier';

/// Models-lane outcome signal (channel provider.routeOutcome, command mark).
/// Recorded only while observation is enabled; the call is fire-and-forget.
const routeOutcomeMarkMethod = 'host/provider.routeOutcome/mark';
const routeOutcomeRetryStronger = 'retry_stronger';

enum RetryStrongerStatus { accepted, alreadyTopTier, failed, unavailable }

class RetryStrongerResult {
  const RetryStrongerResult(this.status, {this.turnId, this.tier});
  final RetryStrongerStatus status;
  final String? turnId;
  final Object? tier;
}

bool _isTopTier(Object e) => '$e'.contains('alreadyTopTier');

/// [retriedTurnId] is the turn the user judged insufficient; it is what the
/// outcome mark records.
Future<RetryStrongerResult> retryStronger(
  HostRpc? rpc, {
  required String sessionId,
  String? retriedTurnId,
}) async {
  if (rpc == null) {
    return const RetryStrongerResult(RetryStrongerStatus.unavailable);
  }
  try {
    final res = await rpc(retryStrongerMethod, {'sessionId': sessionId});
    final m = res is Map ? res : const {};
    final turnId = m['turnId'] == null ? null : '${m['turnId']}';
    // The signal means "this answer was not good enough": mark the RETRIED
    // turn (the observer only knows turns it has seen; the new turn is unknown
    // at accept time). The returned turn id is kept for the retry's own outcome.
    if (retriedTurnId != null && retriedTurnId.isNotEmpty) {
      unawaited(_mark(rpc, retriedTurnId));
    }
    return RetryStrongerResult(RetryStrongerStatus.accepted,
        turnId: turnId, tier: m['tier']);
  } catch (e) {
    return RetryStrongerResult(_isTopTier(e)
        ? RetryStrongerStatus.alreadyTopTier
        : RetryStrongerStatus.failed);
  }
}

Future<void> _mark(HostRpc rpc, String turnId) async {
  try {
    await rpc(routeOutcomeMarkMethod,
        {'turnId': turnId, 'event': routeOutcomeRetryStronger});
  } catch (_) {
    // Outcome recording is best-effort and off by default.
  }
}

/// True when a stronger tier exists. False on alreadyTopTier or any error.
Future<bool> nextTierAvailable(HostRpc? rpc, String sessionId) async {
  if (rpc == null) return false;
  try {
    final res = await rpc(nextTierMethod, {'sessionId': sessionId});
    return res is Map && res['alreadyTopTier'] != true;
  } catch (_) {
    return false;
  }
}

/// Row id the ladder probe approved for the button (null: none / top tier).
final retryStrongerVerifiedRowProvider =
    StateProvider.family<String?, String>((_, __) => null);
