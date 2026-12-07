import 'host_services.dart';

/// The `access` channel: the user-chosen folders that "all files access" reads.
///
/// It is an `FnChannel` (reev-android/src/lib.rs:738-746), so `params` is a positional argument
/// array and the handler reads its options from the first element - `args.get("path")`
/// (reev-android/src/user_roots.rs:159-176). An object payload is refused by the decoder
/// (reev-protocol/src/services_backend.rs:10-21) with
/// `proto.invalidPayload: params must be an argument array` before the handler is reached.
///
/// Both callers below swallow a failure (a workspace switch that cannot be recorded still
/// switches, a picked folder still opens), so the refusal was invisible: the active workspace was
/// never written and a picked root was never registered.
Future<Object?> setActiveWorkspace(HostRpcArgs rpc, String path) =>
    rpc('host/access/setActiveWorkspace', [{'path': path}]);

Future<Object?> addRoot(HostRpcArgs rpc, String path) =>
    rpc('host/access/addRoot', [{'path': path}]);

/// Takes no options; the empty array is what the decoder turns into "no arguments" for this
/// handler (`a.first()` is null, and `getActiveWorkspace` never reads it).
Future<Object?> getActiveWorkspace(HostRpcArgs rpc) =>
    rpc('host/access/getActiveWorkspace', const []);
