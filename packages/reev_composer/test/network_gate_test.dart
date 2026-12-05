import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_state/reev_state.dart';

import 'fakes.dart';

const ws = WorkspaceKey('/w');
const scope = ComposerScope('ns', 'host', 'p');

/// Draft-mode composer (no session): the first send creates it, so nothing but
/// the gate stands between the tap and the transport.
class Env {
  Env({bool? offline}) : key = const ComposerKey(ws, scope, null) {
    port = FakePort();
    c = ProviderContainer(overrides: [
      conversationTransportProvider.overrideWithValue(FakeTransport()),
      composerPortProvider.overrideWithValue(port),
      if (offline != null)
        composerNetworkGateProvider
            .overrideWithValue(ComposerNetworkGate(offline: offline)),
    ]);
    c.listen(composerFlowProvider(key), (_, _) {});
  }
  late final FakePort port;
  late final ProviderContainer c;
  final ComposerKey key;
  ComposerFlow get flow => c.read(composerFlowProvider(key).notifier);
  ComposerFlowState get state => c.read(composerFlowProvider(key));
  ComposerDraft get draft => c.read(composerDraftProvider(scope));
  ComposerDraftNotifier get draftN => c.read(composerDraftProvider(scope).notifier);
  Future<void> dispose() async => c.dispose();
}

void main() {
  test('default gate allows every send (tests, desktop, demo)', () {
    final c = ProviderContainer();
    addTearDown(c.dispose);
    expect(c.read(composerNetworkGateProvider).offline, isFalse);
  });

  test('offline: the send is refused before the transport, draft kept, no spin',
      () async {
    final e = Env(offline: true);
    addTearDown(e.dispose);
    e.draftN.setText('hello');
    expect(e.flow.canSend, isTrue, reason: 'the button still works');

    expect(await e.flow.submit(), SubmitResult.notSent);
    expect(e.port.sent, isEmpty, reason: 'nothing reached the transport');
    expect(e.state.submitting, isFalse, reason: 'no spinner');
    expect(e.state.error, 'offline');
    expect(e.draft.text, 'hello', reason: 'the text is still there to retry');
  });

  test('online: the same send goes through', () async {
    final e = Env(offline: false);
    addTearDown(e.dispose);
    e.draftN.setText('hello');
    expect(await e.flow.submit(), SubmitResult.sent);
    expect(e.port.sent.single.text, 'hello');
    expect(e.state.error, isNull);
    expect(e.draft.text, '');
  });
}
