import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_app/shell/session_restore.dart';
import 'support/strict_host.dart';

void main() {
  Future<SessionRestoreState> run(Object? Function() answer) async {
    final c = ProviderContainer(overrides: [
      ...strictHostOverrides((String m, Map<String, dynamic> p) async {
            if (m != 'host/oauth/restoreCachedSessionState') {
              throw StateError('unexpected $m');
            }
            return answer();
          }),
    ]);
    addTearDown(c.dispose);
    c.read(sessionRestoreProvider);
    await Future<void>.delayed(Duration.zero);
    return c.read(sessionRestoreProvider);
  }

  test('signed-out maps to ok', () async {
    expect((await run(() => {'status': 'signed-out'})).status,
        SessionRestoreStatus.ok);
  });

  test('authenticated maps to ok', () async {
    expect(
        (await run(() =>
                {'status': 'authenticated', 'userInfo': {'email': 'a@b.c'}}))
            .status,
        SessionRestoreStatus.ok);
  });

  test('reauthentication-required surfaces reason for the prompt', () async {
    final s = await run(
        () => {'status': 'reauthentication-required', 'reason': 'jwt-expired'});
    expect(s.status, SessionRestoreStatus.reauthRequired);
    expect(s.reason, 'jwt-expired');
  });

  test('rpc failure stays quiet', () async {
    final c = ProviderContainer(overrides: [
      hostRpcProvider
          .overrideWith((_) => (String m, Map<String, dynamic> p) async =>
              throw StateError('no oauth dispatch')),
    ]);
    addTearDown(c.dispose);
    c.read(sessionRestoreProvider);
    await Future<void>.delayed(Duration.zero);
    expect(c.read(sessionRestoreProvider).status, SessionRestoreStatus.idle);
  });
}
