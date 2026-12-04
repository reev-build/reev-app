@Timeout(Duration(seconds: 60))
library;

import 'dart:math';
import 'dart:typed_data';

import 'package:crypto/crypto.dart';
import 'package:reev_state/reev_state.dart';
import 'package:test/test.dart';

import 'harness.dart';

void main() {
  if (RustServer.binary == null) {
    test('e2e needs the built dart_e2e_server example', () {}, skip: 'REEV_E2E_SERVER unset - e2e needs the Rust dart_e2e_server example binary; dart-gates has no Rust toolchain, skipped explicitly');
    return;
  }
  late RustServer server;
  late Rig rig;
  late ReevComposerCommands cmds;
  final files = <String, Uint8List>{};
  String? execId = 'exec-1';

  setUp(() async {
    server = await RustServer.start();
    rig = Rig(server, 'sc');
    await rig.repo.connect();
    await waitFor(() => rig.repo.state.snapshot, what: 'snapshot');
    cmds = ReevComposerCommands(rig.transport, attachments: (id) async => PickedAttachment(files[id]!, sessionId: 'sc', mime: 'image/png'),
        foregroundExecutionId: (_) => execId);
  });
  tearDown(() async {
    await rig.dispose();
    await server.stop();
  });

  test('sendText accepted; row projected; command id preserved on the wire', () async {
    final id = cmds.newId();
    rig.repo.markCommandPending(OptimisticCommand(id, 'sendText', 0));
    final o = await cmds.sendText(commandId: id, sessionId: 'sc', text: 'hello', delivery: 'startNow');
    expect(o.outcome, WireSendOutcome.accepted);
    rig.repo.expectAcceptedInputProjection(id);
    await waitFor(() => rig.repo.state.optimisticCommands.isEmpty ? true : null, what: 'overlay settled');
    expect(server.events('command').single['commandId'], id);
    expect(server.events('command').single['type'], 'sendText');
    expect(server.events('resync'), isEmpty);
  });

  test('held-queue guard -> confirmationRequired; with disposition it is admitted', () async {
    server.ctl({'cmd': 'held_choice', 'on': true}); // session state: inputRouting == choice
    final o = await cmds.sendText(commandId: 'c-held', sessionId: 'sc', text: 'hi');
    expect(o.outcome, WireSendOutcome.confirmationRequired);
    final o2 = await cmds.sendText(
        commandId: 'c-held2', sessionId: 'sc', text: 'hi',
        heldQueueDisposition: 'keepQueueAndSend', expectedHeldQueueItemIds: ['q1']);
    expect(o2.outcome, WireSendOutcome.accepted);
    final p = server.events('command').last['payload'] as Map;
    expect(p['heldQueueDisposition'], 'keepQueueAndSend');
    expect(p['expectedHeldQueueItemIds'], ['q1']);
    expect(p['inputOrigin'], 'mobile');
    expect(p.containsKey('mention'), isFalse, reason: '@ mentions live inside text');
  });

  test('draft task first send (sessionId null) goes out as createSession', () async {
    final o = await cmds.sendText(commandId: 'c-new', sessionId: null, text: 'first', workspaceId: 'ws-1');
    expect(o.outcome, WireSendOutcome.accepted);
    expect(server.events('command').single['type'], 'createSession');
    expect(server.events('command').single['payload'], {'workspaceId': 'ws-1', 'firstInput': {'text': 'first'}});
  });

  test('prewarmSession: createSession with workspaceId + sessionId and no firstInput', () async {
    final sid = await cmds.prewarmSession(workspaceId: 'ws-1', sessionId: 'sess-pre');
    expect(sid, 'sess-pre');
    final c = server.events('command').single;
    expect(c['type'], 'createSession');
    expect(c['payload'], {'workspaceId': 'ws-1', 'sessionId': 'sess-pre'});
  });

  test('stop is a stop command on the session', () async {
    await cmds.stop('sc');
    expect(server.events('command').single['type'], 'stop');
    expect((server.events('command').single['payload'] as Map)['expectedForegroundExecutionId'], 'exec-1');
  });

  test('connection lost during sendText throws (never replayed after reconnect)', () async {
    server.ctl({'cmd': 'kill'});
    await waitFor(() => rig.client.isReady ? null : true, what: 'socket down');
    await expectLater(cmds.sendText(commandId: 'c-dead', sessionId: 'sc', text: 'x'),
        throwsA(isA<TransportError>().having((e) => e.isRuntimeRecycle, 'recycle', isTrue)));
    await waitFor(() => server.events('subscribe').length == 2 ? true : null, what: 'repo reconnect');
    expect(server.events('command'), isEmpty);
  });

  test('searchFiles: relativePath mentions, directory flag, one refresh retry on empty', () async {
    final hits = await cmds.searchFiles('/w', 'lib');
    expect(hits.map((h) => h.path), containsAll(['lib/main.dart', 'lib/src/app.dart', 'src/lib.rs']));
    expect((await cmds.searchFiles('/w', 'docs')).firstWhere((h) => h.path == 'docs').isDirectory, isTrue);
    final late = await cmds.searchFiles('/w', 'late'); // only visible after refresh
    expect(late.single.path, 'late.txt');
    final s = server.events('search').toList();
    expect(s.last['refresh'], true);
    expect(s[s.length - 2]['refresh'], false);
  });

  test('upload: 1.3 MiB in 3 chunks, progress, sha256 verified by the server, ref usable in sendText', () async {
    final r = Random(7);
    final data = Uint8List.fromList(List.generate(1300 * 1024, (_) => r.nextInt(256)));
    files['u1'] = data;
    final prog = <double>[];
    final ref = await cmds.uploadAttachment('u1', 'photo.png', prog.add);
    expect(prog.first, 0);
    expect(prog.last, 1.0);
    expect(server.events('upload_begin').single['chunks'], 3);
    final commit = server.events('upload_commit').single;
    expect(commit['bytes'], data.length);
    expect(commit['sha256'], sha256.convert(data).toString());
    final o = await cmds.sendText(commandId: 'c-att', sessionId: 'sc', text: 'see', attachmentRefs: [ref]);
    expect(o.outcome, WireSendOutcome.accepted);
    final att = ((server.events('command').last['payload'] as Map)['attachments'] as List).single as Map;
    expect(att, {'ref': ref, 'fileName': 'photo.png', 'mime': 'image/png', 'bytes': data.length});
  });

  test('upload: empty file ok, over-20MiB refused client-side, unknown ref refused', () async {
    files['e'] = Uint8List(0);
    expect(await cmds.uploadAttachment('e', 'empty', (_) {}), startsWith('att_'));
    files['big'] = Uint8List(20 * 1024 * 1024 + 1);
    await expectLater(cmds.uploadAttachment('big', 'big', (_) {}), throwsA(isA<TransportError>()));
    expect(server.events('upload_begin').length, 1, reason: 'oversize never reaches the server');
    expect(() => cmds.sendText(commandId: 'x', sessionId: 'sc', text: 't', attachmentRefs: ['nope']),
        throwsArgumentError);
  });

  test('upload interrupted by socket loss throws; composer retry starts a fresh upload', () async {
    files['u2'] = Uint8List(1500 * 1024);
    final f = cmds.uploadAttachment('u2', 'x', (p) {
      if (p > 0 && p < 0.5) server.ctl({'cmd': 'kill'});
    });
    await expectLater(f, throwsA(isA<TransportError>()));
    expect(server.events('upload_commit'), isEmpty);
    await rig.repo.retry();
    await waitFor(() => rig.client.isReady ? true : null, what: 'reconnected');
    final ref = await cmds.uploadAttachment('u2', 'x', (_) {});
    expect(ref, startsWith('att_'));
    expect(server.events('upload_begin').length, 2);
  });
}
