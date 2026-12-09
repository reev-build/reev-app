import 'package:flutter_riverpod/flutter_riverpod.dart';

import 'host_services.dart';

/// Hub wire method for the host's settings channel (`setting/update`). It persists the value and
/// applies it to the running engine (`set_ask_auto_resolution` -> `set_enabled`, reev-services
/// rpc.rs), which is what makes the switch stop a countdown that is already running.
const askAutoResolveMethod = 'host/setting/update';

/// The AskUserQuestion switch, pushed to the host. The engine owns the countdown and read this
/// setting only at boot, so a preference kept on the device alone left the screen saying one thing
/// and the engine doing another until the process restarted. Returns false when there is no hub RPC
/// or the call failed; the next save retries.
Future<bool> pushAskAutoResolve(WidgetRef ref, bool enabled) async {
  final rpc = ref.read(hostRpcProvider);
  if (rpc == null) return false;
  try {
    // `{'args': [...]}`, not a bare map: the host's settings channel takes an argument array and
    // refuses an object without one (`proto.invalidPayload`, reev-protocol services_settings.rs `args`).
    await rpc(askAutoResolveMethod, {
      'args': [
        {'askUserQuestionAutoResolutionEnabled': enabled},
      ],
    });
    return true;
  } catch (_) {
    return false;
  }
}
