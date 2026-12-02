import 'package:flutter_riverpod/flutter_riverpod.dart';

import 'host_services.dart';

/// "Max concurrent subagents" (user decision: not hardcoded). The engine reads
/// the cap live but does NOT persist it, so the app persists it and pushes it
/// at startup (once the hub RPC is up) and on every change.
const subagentMaxConcurrentKey = 'reev.subagents.maxConcurrent.v1';
const subagentMaxConcurrentDefault = 4;
const subagentMaxConcurrentMin = 1;
const subagentMaxConcurrentMax = 16;

/// Hub wire method for the engine's `subagent/setLimits` (partial update).
/// ONE place to change once the exact route is confirmed.
const subagentSetLimitsMethod = 'host/agent-control/subagentSetLimits';

int clampSubagentMaxConcurrent(int v) =>
    v.clamp(subagentMaxConcurrentMin, subagentMaxConcurrentMax);

int parseSubagentMaxConcurrent(String? raw) => clampSubagentMaxConcurrent(
    int.tryParse(raw ?? '') ?? subagentMaxConcurrentDefault);

final subagentMaxConcurrentProvider =
    StateProvider<int>((_) => subagentMaxConcurrentDefault);

/// Pushes only `maxConcurrent` (partial update: maxSteps/maxTokens/resultCapChars
/// are left as the engine has them). Returns false when there is no hub RPC or
/// the call failed; callers retry on the next connect.
Future<bool> pushSubagentLimits(WidgetRef ref) async {
  final rpc = ref.read(hostRpcProvider);
  if (rpc == null) return false;
  try {
    await rpc(subagentSetLimitsMethod,
        {'maxConcurrent': ref.read(subagentMaxConcurrentProvider)});
    return true;
  } catch (_) {
    return false;
  }
}
