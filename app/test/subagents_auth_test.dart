import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_app/shell/provider_auth.dart';
import 'package:reev_app/shell/subagents_hub.dart';
import 'package:reev_design/reev_design.dart';

/// The host serves these channels from a positional array
/// (`params: [ ... ]`, services_backend.rs:10-21) whose one element is the
/// payload map the fake above reads; bridge the two.
HostRpcArgs argsOf(HostRpc rpc) => (m, a) async => rpc(
    m,
    a.isNotEmpty && a.first is Map
        ? (a.first as Map).cast<String, dynamic>()
        : const {});

void main() {
  test('subagent runs map hub payload and expose policy', () async {
    final calls = <String>[];
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      calls.add(m);
      if (m == 'host/subagent-runs/list') {
        return {
          'runs': [
            {
              'id': 'r1',
              'name': 'researcher',
              'state': 'running',
              'contextPct': 45,
              'tokens': 12000,
              'depth': 2,
              'costLabel': '\$0.12',
              'turns': 7,
              'updatedLabel': 'now',
              'overrideLabel': 'custom',
            }
          ]
        };
      }
      if (m == 'host/subagent-runs/policyGet') {
        // Envelope, as the service sends it (subagent_runs.rs:25).
        return {
          'policy': {'thresholdPct': 55, 'action': 'handoff', 'maxDepth': 4}
        };
      }
      return null;
    }

    final c = ProviderContainer(
        overrides: [
          hostRpcProvider.overrideWith((_) => rpc),
          // The sign-in controller reads the positional transport as well
          // (host_services.dart:20, provider_auth.dart:115); point it at
          // the same fake so the fixture supplies both.
          hostRpcArgsProvider.overrideWith((_) => argsOf(rpc)),
        ]);
    addTearDown(c.dispose);
    c.read(subagentRunsProvider);
    await Future<void>.delayed(Duration.zero);
    await Future<void>.delayed(Duration.zero);
    final s = c.read(subagentRunsProvider);
    expect(calls, containsAll(
        ['host/subagent-runs/list', 'host/subagent-runs/policyGet']));
    expect(s.view, ReevViewState.content);
    expect(s.runs.single.id, 'r1');
    expect(s.runs.single.state, ReevRunState.running);
    expect(s.runs.single.contextPct, 45);
    expect(s.policy.thresholdPct, 55);
    expect(s.policy.action, ReevContextAction.handoff);
    expect(s.policy.maxDepth, 4);
  });

  test('subagent runs without a hub show the offline state', () {
    final c = ProviderContainer(
        overrides: [hostRpcProvider.overrideWith((_) => null)]);
    addTearDown(c.dispose);
    final s = c.read(subagentRunsProvider);
    expect(s.offline, isTrue);
    expect(s.view, ReevViewState.content);
  });

  test('stop sends the hub command and refreshes', () async {
    final calls = <String>[];
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      calls.add(m);
      if (m == 'host/subagent-runs/list') return {'runs': const []};
      return const {};
    }

    final c = ProviderContainer(
        overrides: [
          hostRpcProvider.overrideWith((_) => rpc),
          // The sign-in controller reads the positional transport as well
          // (host_services.dart:20, provider_auth.dart:115); point it at
          // the same fake so the fixture supplies both.
          hostRpcArgsProvider.overrideWith((_) => argsOf(rpc)),
        ]);
    addTearDown(c.dispose);
    c.read(subagentRunsProvider);
    await Future<void>.delayed(Duration.zero);
    await c.read(subagentRunsProvider.notifier).stop('r1');
    expect(calls, contains('host/subagent-runs/stop'));
  });

  test('chatgpt sign-in: begin enters waiting with the authorize URL',
      () async {
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      if (m == 'host/provider.auth.chatgpt/status') {
        return {'signedIn': false};
      }
      if (m == 'host/provider.auth.chatgpt/begin') {
        return {
          'authorizeUrl': 'https://auth.example/abc',
          'state': 'st-1',
          'redirectUri': 'http://127.0.0.1:1455/auth/callback',
          'expiresInSec': 600,
        };
      }
      return null;
    }

    final c = ProviderContainer(
        overrides: [
          hostRpcProvider.overrideWith((_) => rpc),
          // The sign-in controller reads the positional transport as well
          // (host_services.dart:20, provider_auth.dart:115); point it at
          // the same fake so the fixture supplies both.
          hostRpcArgsProvider.overrideWith((_) => argsOf(rpc)),
        ]);
    addTearDown(c.dispose);
    c.read(chatGptAuthProvider);
    await Future<void>.delayed(Duration.zero);
    final url = await c.read(chatGptAuthProvider.notifier).begin();
    expect(url, 'https://auth.example/abc');
    final s = c.read(chatGptAuthProvider);
    expect(s.step, ReevSignInStep.waiting);
    expect(s.flowState, 'st-1');
    expect(s.redirectUri, contains('/auth/callback'));
  });

  test('chatgpt sign-in: complete with signedIn finishes the flow', () async {
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      switch (m) {
        case 'host/provider.auth.chatgpt/status':
          return {'signedIn': false, 'pending': const {}};
        case 'host/provider.auth.chatgpt/begin':
          return {
            'authorizeUrl': 'https://auth.example/abc',
            'state': 'st-1',
            'redirectUri': 'http://127.0.0.1:1455/auth/callback',
          };
        case 'host/provider.auth.chatgpt/complete':
          expect(p['state'], 'st-1');
          expect(p['callback'], contains('code='));
          return {
            'signedIn': true,
            'planUsageGranted': true,
            'email': 'user@example.com',
          };
      }
      return null;
    }

    final c = ProviderContainer(
        overrides: [
          hostRpcProvider.overrideWith((_) => rpc),
          // The sign-in controller reads the positional transport as well
          // (host_services.dart:20, provider_auth.dart:115); point it at
          // the same fake so the fixture supplies both.
          hostRpcArgsProvider.overrideWith((_) => argsOf(rpc)),
        ]);
    addTearDown(c.dispose);
    c.read(chatGptAuthProvider);
    await Future<void>.delayed(Duration.zero);
    await c.read(chatGptAuthProvider.notifier).begin();
    await c
        .read(chatGptAuthProvider.notifier)
        .complete('http://127.0.0.1:1455/auth/callback?code=xyz&state=st-1');
    final s = c.read(chatGptAuthProvider);
    expect(s.step, ReevSignInStep.success);
    expect(s.signedIn, isTrue);
    expect(s.email, 'user@example.com');
  });
}
