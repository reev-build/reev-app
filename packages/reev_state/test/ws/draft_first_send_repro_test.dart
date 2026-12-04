@Timeout(Duration(seconds: 60))
library;

import 'package:reev_state/reev_state.dart';
import 'package:test/test.dart';

import 'harness.dart';

/// Field repro (2026-12-02 emulator, merged build): prewarm a draft session,
/// subscribe, first sendText. The ack is accepted and the online frame
/// arrives, but the emulator shows no user bubble and a resync fires ~2s
/// later. This test pins the expected healthy behavior.
void main() {
  if (RustServer.binary == null) {
    test('e2e needs the built dart_e2e_server example', () {}, skip: 'REEV_E2E_SERVER unset - e2e needs the Rust dart_e2e_server example binary; dart-gates has no Rust toolchain, skipped explicitly');
    return;
  }
  late RustServer server;
  late Rig rig;
  late ReevComposerCommands cmds;

  setUp(() async {
    server = await RustServer.start();
    rig = Rig(server, 'draft-repro-1');
    await rig.repo.connect();
    await waitFor(() => rig.repo.state.snapshot, what: 'snapshot');
    cmds = ReevComposerCommands(rig.transport,
        attachments: (id) => throw UnimplementedError());
  });
  tearDown(() async {
    await rig.dispose();
    await server.stop();
  });

  test('prewarmed draft session: first sendText projects the user row, no resync', () async {
    // Prewarm: createSession with the client-picked id, no firstInput.
    final sid = await cmds.prewarmSession(
        workspaceId: '/w', sessionId: 'draft-repro-1');
    expect(sid, 'draft-repro-1');

    final id = cmds.newId();
    rig.repo.markCommandPending(OptimisticCommand(id, 'sendText', 0));
    final o = await cmds.sendText(
        commandId: id, sessionId: 'draft-repro-1', text: 'first');
    expect(o.outcome, WireSendOutcome.accepted);

    // The user row must project from the online frame.
    await waitFor(() {
      final s = rig.repo.state.snapshot;
      if (s == null) return null;
      for (final r in s.rows.window) {
        if (r['kind'] == 'userInput' && r['text'] == 'first') return true;
      }
      return null;
    }, what: 'user row projected');

    // No gap / resync may fire on a healthy first-frame path.
    await Future<void>.delayed(const Duration(milliseconds: 2500));
    expect(server.events('resync'), isEmpty,
        reason: 'resync after a healthy online frame means the gap check misfired');
  });

  test('wire-created session appears in the sessions-index after first send', () async {
    final idx = WsSessionsIndexTransport(rig.client);
    final seen = <String>[];
    await idx.subscribe('/w', onFrame: (f) {
      for (final x in (f.snapshot?['sessions'] as List? ?? const [])) {
        seen.add('${(x as Map)['sessionId']}');
      }
      for (final d in f.deltas ?? const <Map<String, dynamic>>[]) {
        final sm = d['summary'] ?? d['session'];
        if (sm is Map) seen.add('${sm['sessionId']}');
        seen.add('delta:${d['op']}:${d['sessionId'] ?? ''}');
      }
    });
    await cmds.prewarmSession(workspaceId: '/w', sessionId: 'idx-1');
    final id = cmds.newId();
    final o = await cmds.sendText(commandId: id, sessionId: 'idx-1', text: 'hi');
    expect(o.outcome, WireSendOutcome.accepted);
    await waitFor(() => seen.any((e) => e.contains('idx-1')) ? true : null,
        what: 'idx-1 in sessions-index', timeout: const Duration(seconds: 6));
  });
}
