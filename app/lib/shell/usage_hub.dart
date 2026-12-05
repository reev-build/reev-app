import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_settings/reev_settings.dart';

import 'package:reev_state/reev_state.dart' as rs;

import 'host_services.dart';

/// The exact params array sent to host/usage/summary for the day series
/// (asserted in tests).
const usageSummaryArgs = <Object?>[
  {'range': 'all', 'groupBy': 'day'},
];

/// The second call: the same store grouped by model, for the model shares.
/// The store accepts one grouping per call, so the page needs both.
const usageModelSummaryArgs = <Object?>[
  {'range': 'all', 'groupBy': 'model'},
];

/// One answer from the usage store. [snapshot] is null for an empty store
/// (a success with zero calls); the wrapper exists so an empty store is
/// "ready, nothing yet" and not confused with "not loaded" (a null provider
/// value maps to the connecting state).
class UsageValue {
  const UsageValue(this.snapshot);
  final UsageSnapshot? snapshot;
}

/// host/usage/summary {range: 'all', groupBy: 'day'}: the on-device usage
/// store (agent/usage.db), not the coding-plan usage monitor. One call
/// carries the all-time total and the per-day series. A hub without the
/// store answers a plain "usage store unavailable" error, which surfaces
/// as the page's error state rather than as an empty page. autoDispose so
/// each visit to Settings re-reads the store (calls made since last time).
final usageSummaryProvider = FutureProvider.autoDispose<UsageValue?>((ref) async {
  final rpc = ref.watch(hostRpcArgsProvider);
  if (rpc == null) return null;
  // The usage channel takes an argument ARRAY: one object as the first arg.
  // Two calls, because the store groups by one dimension per call: the day
  // series and the model shares. A model call that fails does not take the
  // page down - the day rows are still true - so the shares are simply absent.
  final Object? res;
  Object? models;
  try {
    res = await rpc('host/usage/summary', usageSummaryArgs);
  } on rs.TransportError catch (e) {
    throw Exception(usageErrorText(e.message));
  }
  try {
    models = await rpc('host/usage/summary', usageModelSummaryArgs);
  } on rs.TransportError {
    models = null;
  }
  return UsageValue(usageSnapshotFromSummary(res, modelSummary: models));
});

/// The hub replies `{error:{code,message}}` with code == message for the
/// unavailable store, which the transport renders as "code: message". Collapse
/// that doubled text so the page shows "usage store unavailable" once.
String usageErrorText(String raw) {
  final i = raw.indexOf(': ');
  if (i > 0 && raw.substring(0, i) == raw.substring(i + 2)) return raw.substring(0, i);
  return raw;
}
