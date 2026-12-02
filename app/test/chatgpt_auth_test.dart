import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_app/shell/provider_auth.dart';
import 'package:reev_design/reev_design.dart';

void main() {
  ProviderContainer make(HostRpc rpc) {
    final c = ProviderContainer(overrides: [hostRpcProvider.overrideWithValue(rpc)]);
    addTearDown(c.dispose);
    return c;
  }

  test('begin omits redirectUri and uses the returned one', () async {
    final calls = <String, Map<String, dynamic>>{};
    final c = make((m, p) async {
      calls[m] = p;
      if (m.endsWith('begin')) {
        return {
          'authorizeUrl': 'https://auth.example/x',
          'state': 's',
          'redirectUri': 'http://127.0.0.1:1455/auth/callback',
          'expiresInSec': 600,
          'loopback': true,
        };
      }
      return {'signedIn': false, 'pending': <String, Object?>{}};
    });
    final url = await c.read(chatGptAuthProvider.notifier).begin();
    expect(url, 'https://auth.example/x');
    expect(calls['host/provider.auth.chatgpt/begin'], isEmpty);
    final s = c.read(chatGptAuthProvider);
    expect(s.step, ReevSignInStep.waiting);
    expect(s.redirectUri, 'http://127.0.0.1:1455/auth/callback');
    c.read(chatGptAuthProvider.notifier).cancelFlow();
  });

  test('a hub error never reaches the visible message, only the details', () async {
    final c = make((m, p) async {
      if (m.endsWith('begin')) throw Exception('TransportError: connection refused');
      return {'signedIn': false};
    });
    await c.read(chatGptAuthProvider.notifier).begin();
    final s = c.read(chatGptAuthProvider);
    expect(s.step, ReevSignInStep.error);
    expect(s.errorMessage, isNull);
    expect(s.errorDetails, contains('connection refused'));
  });

  test('poll done finishes via status with email and plan', () async {
    final calls = <String, Map<String, dynamic>>{};
    final c = make((m, p) async {
      calls[m] = p;
      if (m.endsWith('begin')) {
        return {'authorizeUrl': 'https://auth.example/x', 'state': 's', 'expiresInSec': 600};
      }
      if (m.endsWith('poll')) return {'status': 'done'};
      return {'signedIn': true, 'email': 'a@b.c', 'planUsageGranted': true};
    });
    await c.read(chatGptAuthProvider.notifier).begin();
    // Poll runs every 1s; give it room to fire and settle.
    await Future<void>.delayed(const Duration(milliseconds: 1500));
    final s = c.read(chatGptAuthProvider);
    expect(calls['host/provider.auth.chatgpt/poll'], {'state': 's'});
    expect(s.step, ReevSignInStep.success);
    expect(s.signedIn, isTrue);
    expect(s.email, 'a@b.c');
    expect(s.planUsageGranted, isTrue);
  });

  test('poll error surfaces the code in details, never the raw title', () async {
    final c = make((m, p) async {
      if (m.endsWith('begin')) {
        return {'authorizeUrl': 'https://auth.example/x', 'state': 's', 'expiresInSec': 600};
      }
      if (m.endsWith('poll')) {
        return {'status': 'error', 'code': 'chatgpt.denied', 'error': 'user declined'};
      }
      return {'signedIn': false};
    });
    await c.read(chatGptAuthProvider.notifier).begin();
    await Future<void>.delayed(const Duration(milliseconds: 1500));
    final s = c.read(chatGptAuthProvider);
    expect(s.step, ReevSignInStep.error);
    expect(s.errorMessage, isNull);
    expect(s.errorCode, 'chatgpt.denied');
    expect(s.errorDetails, 'chatgpt.denied: user declined');
  });
}
