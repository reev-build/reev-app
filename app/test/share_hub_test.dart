import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_app/shell/share_hub.dart';
import 'package:reev_state/reev_state.dart';

const ws = WorkspaceKey('/w');

/// The hub's real ConversationSharePreflightResult, minus nothing the sheet
/// reads. A stub with invented keys (`suggestedTitle`, `warnings`) is how the
/// sheet's invented read stayed green while it always produced an empty title.
Map<String, dynamic> preflightResult() => {
      'revision': 1,
      'logEpoch': 1,
      'capabilitiesFingerprint': 'fp-1',
      'blockingIssues': [],
      'skippableWarnings': [],
      'deferredIssues': [],
      'supportedArtifactTypes': ['markdown'],
      'turnResults': [
        {
          'productTurnId': 'pt-1',
          'turnFingerprint': 'tf-1',
          'rowBudget': {'count': 3, 'limit': 100},
          'blockingIssues': [],
          'skippableWarnings': [],
          'deferredIssues': [],
        },
      ],
    };
const arg = (ws, 's1');

class FakeRpc {
  final calls = <(String, Map<String, dynamic>)>[];
  Object? Function(String method)? responder;
  Object? error;
  Future<Object?> call(String method, Map<String, dynamic> params) async {
    calls.add((method, params));
    if (error != null) throw error!;
    return responder?.call(method);
  }
}

ProviderContainer mk(FakeRpc rpc) {
  final c = ProviderContainer(overrides: [hostRpcProvider.overrideWithValue(rpc.call)]);
  addTearDown(c.dispose);
  return c;
}

void main() {
  test('capabilities parse; publish/import gates', () async {
    final rpc = FakeRpc()..responder = (m) => {'publish': true, 'import': false, 'accessModes': ['anyone', 'signIn']};
    final c = mk(rpc);
    final ctl = c.read(shareProvider(arg).notifier);
    final caps = await ctl.loadCapabilities();
    expect(caps!.publish, isTrue);
    expect(caps.import, isFalse);
    expect(caps.accessModes, ['anyone', 'signIn']);
    expect(rpc.calls.map((x) => x.$1), contains('host/conversation-share/getCapabilities'));
  });

  test('preflight mints an idempotent attempt; publish reuses it across retries', () async {
    final rpc = FakeRpc();
    final c = mk(rpc);
    final ctl = c.read(shareProvider(arg).notifier);
    rpc.responder = (m) => m.endsWith('preflight') ? preflightResult() : null;
    expect(await ctl.preflight(), isTrue);
    final a1 = c.read(shareProvider(arg)).attempt!;
    expect(a1.clientRequestId, startsWith('share-'));
    expect(rpc.calls.last.$2, {'workspacePath': '/w', 'sessionId': 's1', 'selection': {'kind': 'all'}});

    // The acknowledgment is the user's: a preflight alone sends none, and a
    // publish without one is refused before it reaches the hub.
    expect(a1.disclosureAcceptedAt, isNull);
    expect(await ctl.publish(title: 'T', accessMode: 'anyone'), isFalse);
    expect(rpc.calls.where((x) => x.$1.endsWith('/publish')), isEmpty);

    ctl.acknowledgeDisclosure();
    final acceptedAt = c.read(shareProvider(arg)).attempt!.disclosureAcceptedAt!;

    // transient failure -> same id and same acknowledgment on retry
    rpc.error = Exception('timeout');
    expect(await ctl.publish(title: 'T', accessMode: 'anyone'), isFalse);
    rpc.error = null;
    rpc.responder = (m) => {'url': 'https://share/x', 'shareCode': 'ABC'};
    expect(await ctl.publish(title: 'T', accessMode: 'anyone'), isTrue);
    final pubs = rpc.calls.where((c) => c.$1.endsWith('/publish')).toList();
    expect(pubs, hasLength(2));
    expect(pubs[0].$2['clientRequestId'], a1.clientRequestId);
    expect(pubs[1].$2['clientRequestId'], a1.clientRequestId);
    expect(pubs[0].$2['disclosureAcceptedAt'], acceptedAt);
    expect(pubs[1].$2['disclosureAcceptedAt'], acceptedAt);
    expect(c.read(shareProvider(arg)).phase, SharePhase.success);
    expect(c.read(shareProvider(arg)).shareUrl, 'https://share/x');
    expect(c.read(shareProvider(arg)).shareCode, 'ABC');
  });

  test('the disclosure tick is per attempt and cannot move', () async {
    final rpc = FakeRpc();
    final c = mk(rpc);
    final ctl = c.read(shareProvider(arg).notifier);
    rpc.responder = (m) => {};
    expect(await ctl.preflight(), isTrue);
    expect(c.read(shareProvider(arg)).attempt!.disclosureAcceptedAt, isNull);

    ctl.acknowledgeDisclosure();
    final first = c.read(shareProvider(arg)).attempt!.disclosureAcceptedAt!;
    // A second tick must not move the timestamp a retry has to reuse.
    await Future<void>.delayed(const Duration(milliseconds: 5));
    ctl.acknowledgeDisclosure();
    expect(c.read(shareProvider(arg)).attempt!.disclosureAcceptedAt, first);

    // A fresh attempt starts unacknowledged: the user ticks again.
    expect(await ctl.preflight(), isTrue);
    expect(c.read(shareProvider(arg)).attempt!.disclosureAcceptedAt, isNull);
  });

  test('3211/3212 retire the attempt; re-preflight mints a new id', () async {
    final rpc = FakeRpc();
    final c = mk(rpc);
    final ctl = c.read(shareProvider(arg).notifier);
    rpc.responder = (m) => {};
    await ctl.preflight();
    ctl.acknowledgeDisclosure();
    final a1 = c.read(shareProvider(arg)).attempt!;
    rpc.error = Exception('3211: payload conflict');
    expect(await ctl.publish(title: 'T', accessMode: 'anyone'), isFalse);
    expect(c.read(shareProvider(arg)).attempt, isNull);
    rpc.error = null;
    await ctl.preflight();
    final a2 = c.read(shareProvider(arg)).attempt!;
    expect(a2.clientRequestId, isNot(a1.clientRequestId));
  });

  test('publish without attempt is a no-op false', () async {
    final rpc = FakeRpc();
    final c = mk(rpc);
    expect(await c.read(shareProvider(arg).notifier).publish(title: 'T', accessMode: 'anyone'), isFalse);
    expect(rpc.calls.where((x) => x.$1.endsWith('/publish')), isEmpty);
  });
}
