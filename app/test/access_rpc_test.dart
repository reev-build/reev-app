import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/access_rpc.dart';
import 'package:reev_app/shell/host_services.dart';

/// The `access` channel is an `FnChannel` (reev-android/src/lib.rs:738-746) over the host's
/// argument-array decoder (reev-protocol/src/services_backend.rs:10-21): its handler reads its
/// options from `a.first()` (reev-android/src/user_roots.rs:159-160). An object payload is refused
/// with `proto.invalidPayload: params must be an argument array` before the handler, and both app
/// callers swallow that failure - so the workspace switch was recorded nowhere and a picked folder
/// was never added as a root.
void main() {
  late List<(String, List<Object?>)> sent;
  late HostRpcArgs rpc;

  setUp(() {
    sent = [];
    rpc = (method, args) async {
      sent.add((method, args));
      return {'ok': true};
    };
  });

  test('setActiveWorkspace sends the path as an argument array', () async {
    await setActiveWorkspace(rpc, '/storage/emulated/0/Projects/app');
    expect(sent.single.$1, 'host/access/setActiveWorkspace');
    expect(sent.single.$2, [
      {'path': '/storage/emulated/0/Projects/app'}
    ]);
  });

  test('addRoot sends the path as an argument array', () async {
    await addRoot(rpc, '/storage/emulated/0/Projects/app');
    expect(sent.single.$1, 'host/access/addRoot');
    expect(sent.single.$2, [
      {'path': '/storage/emulated/0/Projects/app'}
    ]);
  });

  test('getActiveWorkspace sends no arguments', () async {
    await getActiveWorkspace(rpc);
    expect(sent.single.$1, 'host/access/getActiveWorkspace');
    expect(sent.single.$2, isEmpty);
  });
}
