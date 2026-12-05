import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_settings/reev_settings.dart';

import 'host_services.dart';

/// Execution environment: hub channel `host/execution-profile`
/// (get / save). Same shape as the db-profile channel: the args ride in
/// `{'args': [...]}` and the save answers the fresh bundle.
///
/// The channel is served by the same Rust service that answers
/// `/api/v1/execution-profile` on the hub port, so the settings page and the
/// web UI read one file and cannot disagree.
final executionProfileProvider = FutureProvider<ExecutionProfileBundle?>((ref) async {
  final rpc = ref.watch(hostRpcProvider);
  if (rpc == null) return null;
  try {
    return ExecutionProfileBundle.fromJson(
      await rpc('host/execution-profile/get', {'args': []}),
    );
  } catch (_) {
    // Hub without the channel (older build): section stays hidden.
    return null;
  }
});

Future<ExecutionProfileBundle> saveExecutionProfile(
  HostRpc rpc,
  ExecutionProfileDraft d,
) async => ExecutionProfileBundle.fromJson(
  await rpc('host/execution-profile/save', {
    'args': [
      {'mode': d.mode.wire},
    ],
  }),
);
