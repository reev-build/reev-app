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

  test('begin sends the redirectUri and opens the returned URL', () async {
    final calls = <String, Map<String, dynamic>>{};
    final c = make((m, p) async {
      calls[m] = p;
      if (m.endsWith('begin')) {
        return {'authorizeUrl': 'https://auth.example/x', 'state': 's', 'redirectUri': kChatGptRedirectUri};
      }
      return {'signedIn': false, 'pending': {'state': 's'}};
    });
    final url = await c.read(chatGptAuthProvider.notifier).begin();
    expect(url, 'https://auth.example/x');
    expect(calls['host/provider.auth.chatgpt/begin'], {'redirectUri': kChatGptRedirectUri});
    c.read(chatGptAuthProvider.notifier).cancelFlow();
  });

  test('a hub error never reaches the visible message, only the details', () async {
    final c = make((m, p) async {
      if (m.endsWith('begin')) throw Exception('TransportError: redirectUri is required');
      return {'signedIn': false};
    });
    await c.read(chatGptAuthProvider.notifier).begin();
    final s = c.read(chatGptAuthProvider);
    expect(s.step, ReevSignInStep.error);
    expect(s.errorMessage, isNull);
    expect(s.errorDetails, contains('redirectUri is required'));
  });
}
