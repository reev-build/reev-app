import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_settings/reev_settings.dart';
import 'package:reev_state/reev_state.dart' as rs;

import '../screens/session_screen.dart' show activeSessionIdProvider;
import 'host_services.dart';

// Method paths, the `usage` channel and the array-of-args convention are
// confirmed by the backend read (handler takes a.first() as the args object).
const budgetGetMethod = 'host/usage/budget.get';
const budgetSetMethod = 'host/usage/budget.set';
const budgetApproveMethod = 'host/usage/budget.approve';

/// Current budget. A hub without the budget channel yields null (the card
/// shows "unavailable"), not a fake "no limit". autoDispose: re-read on
/// each Settings visit and after set/approve via invalidate.
final budgetProvider = FutureProvider.autoDispose<UsageBudget?>((ref) async {
  final rpc = ref.watch(hostRpcArgsProvider);
  if (rpc == null) return null;
  try {
    // With a sessionId the reply also carries session-scope rows.
    final sid = ref.watch(activeSessionIdProvider);
    return UsageBudget.fromJson(await rpc(budgetGetMethod, budgetGetArgs(sid)));
  } on rs.TransportError {
    return null;
  }
});

/// Sets (or, with null, removes) the daily usd limit. The reply nests the
/// budget and has no status rows, so callers re-read via budgetProvider.
/// Saving clears all approvals on the backend.
Future<void> setBudget(HostRpcArgs rpc, double? dailyUsd) =>
    rpc(budgetSetMethod, budgetSetPatch(dailyUsd));

/// budget.approve requires a sessionId (backend: "sessionId is required").
/// budget.approve approves EVERY exceeded row, session and daily (see
/// budgetApproveArgs). Its reply count includes already-approved rows, so it
/// only decides whether to re-read; the answer the card shows comes from a
/// fresh budget.get (a daily row with approved true). One extra read on a
/// user-initiated action.
Future<({int? count, bool? dailyLifted})> approveBudgetOverrun(
  HostRpcArgs rpc,
  String sessionId,
) async {
  final count = BudgetApproveResult.countFrom(
    await rpc(budgetApproveMethod, budgetApproveArgs(sessionId)),
  );
  if (!BudgetApproveResult.needsReread(count)) {
    return (count: count, dailyLifted: false);
  }
  try {
    final fresh = UsageBudget.fromJson(
      await rpc(budgetGetMethod, budgetGetArgs(sessionId)),
    );
    return (count: count, dailyLifted: BudgetApproveResult.dailyApprovedIn(fresh));
  } catch (_) {
    return (count: count, dailyLifted: null); // approve itself succeeded
  }
}

/// A null budget is an answer (channel missing: card says "unavailable"), so
/// a loaded null is ready; loadStateOf would keep it "connecting" forever.
LoadState budgetLoadState(AsyncValue<UsageBudget?> v, {Future<void> Function()? retry}) =>
    v.hasValue && !v.hasError ? const LoadState(LoadPhase.ready) : loadStateOf(v, retry: retry);
