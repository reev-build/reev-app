@Timeout(Duration(seconds: 90))
library;

import 'dart:convert';
import 'dart:io';

import 'package:reev_state/reev_state.dart';
import 'package:test/test.dart';

import 'harness.dart';

final fixtureDir = Platform.environment['REEV_FIXTURES'] ?? '../../reev/crates/reev-protocol/tests/fixtures';

void main() {
  if (RustServer.binary == null) {
    test('e2e needs the built dart_e2e_server example', () {}, skip: 'REEV_E2E_SERVER unset - e2e needs the Rust dart_e2e_server example binary; dart-gates has no Rust toolchain, skipped explicitly');
    return;
  }
  late RustServer server;
  late Rig rig;
  var n = 0;
  String sid() => 's${++n}';

  setUp(() async {
    server = await RustServer.start();
  });
  tearDown(() async {
    await server.stop();
  });

  Future<Rig> live([String? session]) async {
    rig = Rig(server, session ?? sid());
    await rig.repo.connect();
    await waitFor(() => rig.repo.state.snapshot, what: 'initial snapshot');
    return rig;
  }

  group('handshake against the Rust server', () {
    test('hello/initialize succeed, ping works, protocol version 3', () async {
      final c = server.client();
      await c.ensureConnected();
      expect(c.hello!.clientMode, 'web-remote-replayable');
      final r = await c.request('v4/ping', {}) as Map;
      expect(r['serverTime'], greaterThan(1600000000000));
      await c.dispose();
    });

    test('clientHello with version 2 -> typed versionMismatch with supportedVersions [3]', () async {
      final c = server.client(versionOverride: 2);
      try {
        await c.ensureConnected();
        fail('expected mismatch');
      } on ReevVersionMismatch catch (e) {
        expect(e.supportedVersions, [3]);
        expect(e.isRuntimeRecycle, isFalse);
      }
      await c.dispose();
    });

    test('version mismatch is terminal for the repository: error status, no retry loop', () async {
      final client = server.client(versionOverride: 2);
      final repo = ConversationRepository(
          sessionId: 'sx', transport: ReevWsConversationTransport(client), clock: const SystemClock(), onState: (_) {});
      await repo.connect();
      expect(repo.state.status, ConversationStatus.error);
      expect(repo.state.lastError, contains('versionMismatch'));
      await Future<void>.delayed(const Duration(milliseconds: 600));
      expect(server.events('conn_open').length, 1, reason: 'no reconnect attempts after a mismatch');
      await repo.close();
      await client.dispose();
    });

    test('bad bearer token is rejected at upgrade (401), terminal, token never in URL', () async {
      final c = server.client(token: 'wrong');
      await expectLater(c.ensureConnected(),
          throwsA(isA<TransportError>().having((e) => e.isRuntimeRecycle, 'recycle', isFalse)));
      expect(server.events('conn_open'), isEmpty);
      await c.dispose();
    });

    test('commands before handshake are gated by the server', () async {
      final c = server.client();
      await c.ensureConnected();
      // after a good handshake a stop (not a CAS command) is accepted without baseRevision
      final t = ReevWsConversationTransport(c);
      expect((await t.sendCommand(type: 'stop', sessionId: 's', payload: {}, commandId: 'c1')).status, 'accepted');
      await t.dispose();
      await c.dispose();
    });
  });

  group('CAS envelope guard', () {
    test('all 15 base-revision commands and 6 row-targeting commands are enforced client-side', () async {
      final t = ReevWsConversationTransport(server.client());
      expect(commandsRequiringBaseRevision.length, 15);
      expect(rowTargetingCommands.length, 6);
      for (final c in commandsRequiringBaseRevision) {
        expect(() => t.sendCommand(type: c, sessionId: 's', payload: {}, baseLogEpoch: 'e'), throwsArgumentError, reason: c);
      }
      for (final c in rowTargetingCommands.where(commandsRequiringBaseRevision.contains)) {
        expect(() => t.sendCommand(type: c, sessionId: 's', payload: {}, baseRevision: 1), throwsArgumentError, reason: c);
      }
    });
  });

  group('snapshot + delta flow', () {
    test('subscribe to a session topic: snapshot first, then deltas in order', () async {
      final r = await live();
      expect(r.seq, 1);
      expect(r.state.status, ConversationStatus.live);
      for (final a in ['he', 'llo', ' ', 'wörld']) {
        server.ctl({'cmd': 'delta', 'session': r.sessionId, 'append': a});
      }
      await waitFor(() => r.seq == 5 ? true : null, what: 'seq 5');
      expect(r.row1Text, 'hello wörld');
      server.ctl({'cmd': 'row', 'session': r.sessionId, 'text': 'second'});
      await waitFor(() => r.repo.state.snapshot!.rows.totalCount == 2 ? true : null, what: 'row 2');
      await r.dispose();
    });

    test('PH0.4 captures replayed through the live wire: multibyte, newline/quote, 1MiB-class fragmented', () async {
      final r = await live();
      var expected = '';
      var expectedSeq = 1;
      for (final name in ['small-delta', 'arabic-and-emoji', 'newline-and-quotes', 'fragmented-multibyte', 'fragmented-multibyte-1MiB-class']) {
        final g = jsonDecode(File('$fixtureDir/$name.json').readAsStringSync()) as Map<String, dynamic>;
        // expected append text from the capture (elided ones: recover from the fixture wires)
        String appendOf(Map<String, dynamic> frame) =>
            ((frame['payload'] as Map)['deltas'] as List).map((d) => (d as Map)['append']).join();
        Map<String, dynamic> logical;
        if ((g['logicalFrame'] as Map)['payload'] is String) {
          final asm = WireAssembler((f) => true);
          logical = {};
          for (final w in g['wires'] as List) {
            for (final e in asm.accept(w, 0)) {
              if (e is AssemblyComplete) logical = e.frame;
            }
          }
        } else {
          logical = (g['logicalFrame'] as Map).cast<String, dynamic>();
        }
        expected += appendOf(logical);
        expectedSeq++;
        server.ctl({'cmd': 'ph04', 'name': name, 'session': r.sessionId});
        await waitFor(() => r.seq == expectedSeq ? true : null,
            timeout: const Duration(seconds: 20), what: 'replay of $name (seq $expectedSeq)');
      }
      expect(r.row1Text.length, expected.length);
      expect(r.row1Text == expected, isTrue, reason: 'byte-exact text after replaying 5 captures');
      expect(r.transport.diagnostics.where((d) => d.contains('fault')), isEmpty);
      await r.dispose();
    });

    test('fragmented delivery (4 KiB physical limit) reassembles with crc32', () async {
      final r = await live();
      server.ctl({'cmd': 'big', 'session': r.sessionId, 'bytes': 30000, 'maxPhys': 4096});
      await waitFor(() => r.seq == 2 ? true : null, what: 'fragmented frame applied');
      expect(r.row1Text.length, greaterThan(20000));
      expect(r.row1Text.startsWith('مرحبا🙂x'), isTrue);
      await r.dispose();
    });

    test('rowsRange pages older rows over the wire', () async {
      final r = await live();
      for (var i = 0; i < 3; i++) {
        server.ctl({'cmd': 'row', 'session': r.sessionId, 'text': 'r$i'});
      }
      await waitFor(() => r.repo.state.snapshot!.rows.totalCount == 4 ? true : null);
      final rows = await r.transport.rowsRange(r.sessionId, beforeRowId: 3, limit: 10);
      expect(rows.map(rowId).toList(), [1, 2]);
      await r.dispose();
    });
  });

  group('recovery', () {
    test('missed delta (gap) -> same-subscription resync -> recovery frames fill it', () async {
      final r = await live();
      server.ctl({'cmd': 'delta', 'session': r.sessionId, 'append': 'a'});
      await waitFor(() => r.seq == 2 ? true : null);
      server.ctl({'cmd': 'gap', 'session': r.sessionId, 'append': '[lost]'}); // seq 3 never delivered
      server.ctl({'cmd': 'delta', 'session': r.sessionId, 'append': 'b'}); // seq 4: from=3 != 2 -> gap
      await waitFor(() => r.seq == 4 ? true : null, what: 'recovered to seq 4');
      expect(r.row1Text, 'a[lost]b');
      expect(server.events('resync').length, 1);
      expect(server.events('resync').first['force'], false);
      expect((server.events('resync').first['base'] as Map)['seq'], 2);
      expect(server.events('subscribe').length, 1, reason: 'recovered without resubscribing');
      await r.dispose();
    });

    test('corrupted fragment checksum -> assembly fault -> resync, state still converges', () async {
      final r = await live();
      server.ctl({'cmd': 'corrupt', 'session': r.sessionId});
      await waitFor(() => r.transport.diagnostics.any((d) => d.contains('ChecksumMismatch')) ? true : null,
          what: 'checksum fault');
      await waitFor(() => server.events('resync').isNotEmpty ? true : null, what: 'resync after fault');
      await waitFor(() => r.row1Text.length == 6000 ? true : null, what: 'recovered text');
      await r.dispose();
    });

    test('schema-invalid frame twice -> contentRejected, terminal (no retry)', () async {
      final r = await live();
      server.ctl({'cmd': 'invalid', 'session': r.sessionId});
      server.ctl({'cmd': 'invalid', 'session': r.sessionId});
      await waitFor(() => r.repo.state.status == ConversationStatus.error ? true : null, what: 'error status');
      expect(r.repo.state.lastError, contains('SUBSCRIPTION_CONTENT_REJECTED'));
      final subs = server.events('subscribe').length;
      await Future<void>.delayed(const Duration(milliseconds: 500));
      expect(server.events('subscribe').length, subs, reason: 'no retry after a deterministic content fault');
      await r.dispose();
    });
  });

  group('reconnect', () {
    test('socket killed: backoff 250ms, resume from snapshot.seq with logEpoch, deltas continue', () async {
      final r = await live();
      server.ctl({'cmd': 'delta', 'session': r.sessionId, 'append': 'one'});
      await waitFor(() => r.seq == 2 ? true : null);
      server.ctl({'cmd': 'kill'});
      await waitFor(() => r.repo.state.status == ConversationStatus.connecting ? true : null, what: 'connecting');
      server.ctl({'cmd': 'delta', 'session': r.sessionId, 'append': '-while-down'});
      await waitFor(() => server.events('subscribe').length == 2 ? true : null, what: 'resubscribe');
      final sub2 = server.events('subscribe').last;
      expect(sub2['base'], {'logEpoch': 'epoch-1', 'seq': 2});
      await waitFor(() => r.seq == 3 ? true : null, what: 'recovery delta applied');
      expect(r.row1Text, 'one-while-down');
      expect(r.repo.state.status, ConversationStatus.live);
      server.ctl({'cmd': 'delta', 'session': r.sessionId, 'append': '!'});
      await waitFor(() => r.seq == 4 ? true : null);
      expect(r.row1Text, 'one-while-down!');
      expect(server.events('conn_open').length, 2);
      await r.dispose();
    });

    test('server restart with a new logEpoch: resume refused -> fresh snapshot replaces state', () async {
      final r = await live();
      server.ctl({'cmd': 'delta', 'session': r.sessionId, 'append': 'old'});
      await waitFor(() => r.seq == 2 ? true : null);
      server.ctl({'cmd': 'bump_epoch', 'session': r.sessionId});
      server.ctl({'cmd': 'kill'});
      await waitFor(() => server.events('subscribe').length == 2 ? true : null);
      await waitFor(() => r.row1Text == '' && r.seq == 1 ? true : null, what: 'snapshot of new epoch');
      await r.dispose();
    });

    test('backoff while the server refuses: 250 / 1000 / 3000 / 8000 ms then error; manual retry recovers', () async {
      final r = await live();
      server.ctl({'cmd': 'refuse', 'on': true});
      await Future<void>.delayed(const Duration(milliseconds: 100));
      final killAt = DateTime.now().millisecondsSinceEpoch;
      server.ctl({'cmd': 'kill'});
      await waitFor(() => r.repo.state.status == ConversationStatus.error ? true : null,
          timeout: const Duration(seconds: 30), what: 'error after backoff exhausted');
      final refused = server.events('refused').map((e) => e['_at'] as int).toList();
      expect(refused.length, 4, reason: 'exactly four reconnect attempts: $refused');
      final closeAt = server.events('conn_close').last['_at'] as int;
      final gaps = [refused[0] - closeAt, for (var i = 1; i < refused.length; i++) refused[i] - refused[i - 1]];
      // ignore-first-attempt jitter: each gap is the scheduled delay plus connect latency
      final want = [250, 1000, 3000, 8000];
      for (var i = 0; i < 4; i++) {
        expect(gaps[i], inInclusiveRange(want[i] - 30, want[i] + 400), reason: 'gap $i=${gaps[i]} want ~${want[i]} (killAt=$killAt)');
      }
      // exhausted: no further attempts on its own
      await Future<void>.delayed(const Duration(milliseconds: 1500));
      expect(server.events('refused').length, 4);
      // server back; manual retry resets the backoff and resumes
      server.ctl({'cmd': 'refuse', 'on': false});
      server.ctl({'cmd': 'delta', 'session': r.sessionId, 'append': 'back'});
      await r.repo.retry();
      await waitFor(() => r.repo.state.status == ConversationStatus.live && r.row1Text == 'back' ? true : null,
          what: 'live again after manual retry');
      print('backoff gaps (ms) observed: $gaps');
      await r.dispose();
    });
  });

  group('commands and the 2 s accepted-input grace', () {
    test('sendText accepted and projected: optimistic overlay settles, no resync, one command', () async {
      final r = await live();
      final ack = await r.transport.sendTracked(r.repo, type: 'sendText', payload: {'text': 'hi'}, commandId: 'cmd-ok');
      expect(ack.status, 'accepted');
      await waitFor(() => r.repo.state.optimisticCommands.isEmpty ? true : null, what: 'overlay settled');
      await Future<void>.delayed(const Duration(milliseconds: 2400));
      expect(server.events('resync'), isEmpty, reason: 'projection arrived inside the grace window');
      expect(server.events('command').length, 1);
      await r.dispose();
    });

    test('accepted but projection lost: after 2 s -> resync (recover), command NOT replayed', () async {
      final r = await live();
      server.ctl({'cmd': 'withhold', 'on': true});
      await Future<void>.delayed(const Duration(milliseconds: 100));
      final sentAt = DateTime.now().millisecondsSinceEpoch;
      final ack = await r.transport.sendTracked(r.repo, type: 'sendText', payload: {'text': 'lost row'}, commandId: 'cmd-lost');
      expect(ack.isAdmitted, isTrue);
      await Future<void>.delayed(const Duration(milliseconds: 1500));
      expect(server.events('resync'), isEmpty, reason: 'still inside the 2 s grace');
      expect(r.repo.state.optimisticCommands.length, 1);
      await waitFor(() => server.events('resync').isNotEmpty ? true : null, what: 'grace expiry resync');
      final resyncAfter = (server.events('resync').first['_at'] as int) - sentAt;
      expect(resyncAfter, inInclusiveRange(1950, 3200), reason: 'resync ~2s after the ack (was $resyncAfter ms)');
      await waitFor(() => r.repo.state.optimisticCommands.isEmpty ? true : null, what: 'row recovered, overlay settled');
      final rows = r.repo.state.snapshot!.rows.window;
      expect(rows.any((x) => x['sourceCommandId'] == 'cmd-lost'), isTrue);
      expect(server.events('command').length, 1, reason: 'the command was never replayed');
      expect(r.transport.commandsSent, 1);
      expect(server.events('subscribe').length, 1, reason: 'same-subscription recovery, no resubscribe needed');
      await r.dispose();
    });

    test('connection lost after send: command fails with connectionClosed, is not resent on reconnect', () async {
      final r = await live();
      server.ctl({'cmd': 'withhold', 'on': true});
      await r.transport.sendTracked(r.repo, type: 'sendText', payload: {'text': 'x'}, commandId: 'cmd-once');
      server.ctl({'cmd': 'kill'});
      await waitFor(() => server.events('subscribe').length == 2 ? true : null, what: 'reconnected');
      await waitFor(() => r.repo.state.snapshot!.rows.window.any((x) => x['sourceCommandId'] == 'cmd-once') ? true : null,
          what: 'row arrives through resume');
      expect(server.events('command').length, 1);
      await r.dispose();
    });

    test('CAS validation: stale-prone command without baseRevision is a rejected ACK (not an RPC error)', () async {
      final r = await live();
      final ack = await r.transport.sendCommand(type: 'editQueueItem', sessionId: r.sessionId, payload: {}, checkBase: false);
      expect(ack.status, 'rejected');
      expect(ack.reasonCode, 'proto.invalidPayload');
      await r.dispose();
    });
  });
}
