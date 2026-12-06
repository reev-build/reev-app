import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:reev_state/reev_state.dart';
import 'package:test/test.dart';

/// Fixtures live in the Rust crate (recorded from the reference TS, PH0.4 captures).
///
/// REEV_FIXTURES wins (CI sets it: linux-gates.yml, goldens.yml,
/// db-profile-goldens.yml). Without it, look in-repo first - the fixtures ship
/// inside this repository at backend/crates/reev-protocol/tests/fixtures - and
/// only then at the sibling `reev/` checkout the original layout assumed. A
/// local run that needs an env var to be green is a run people learn to ignore,
/// and nine PathNotFoundExceptions read exactly like nine wire failures.
String _defaultFixtureDir() {
  const inRepo = '../../backend/crates/reev-protocol/tests/fixtures';
  const sibling = '../../reev/crates/reev-protocol/tests/fixtures';
  if (Directory(inRepo).existsSync()) return inRepo;
  return sibling;
}

final fixtureDir =
    Platform.environment['REEV_FIXTURES'] ?? _defaultFixtureDir();

Map<String, dynamic> fx(String n) =>
    jsonDecode(File('$fixtureDir/$n.json').readAsStringSync()) as Map<String, dynamic>;

class FakeChannel implements WsChannel {
  FakeChannel(this.onSend);
  final void Function(FakeChannel, Map<String, dynamic>) onSend;
  final _ctl = StreamController<String>();
  @override
  Stream<String> get messages => _ctl.stream;
  @override
  void send(String text) => onSend(this, jsonDecode(text) as Map<String, dynamic>);
  void push(Object m) => _ctl.add(jsonEncode(m));
  @override
  Future<void> close() async => _ctl.close();
}

Map<String, dynamic> goodHello({int version = 3}) => {
      'kind': 'hello', 'protocolVersion': version, 'connectionId': 'c1',
      'clientMode': 'web-remote-replayable', 'deliveryProfile': 'replayable', 'serverTime': 1,
      'capabilities': {'nativeDialogs': false, 'localTerminal': false, 'binaryFrames': false, 'compression': 'none'},
      'auth': {},
    };

void main() {
  group('wire assembler vs recorded PH0.4 captures', () {
    const names = [
      'small-delta', 'empty-append', 'arabic-and-emoji', 'newline-and-quotes',
      'fragmented-small-limit', 'fragmented-multibyte', 'fragmented-1MiB-class',
      'fragmented-multibyte-1MiB-class',
    ];
    for (final n in names) {
      test(n, () {
        final g = fx(n);
        final asm = WireAssembler((f) => true);
        AssemblyComplete? done;
        for (final w in (g['wires'] as List)) {
          for (final e in asm.accept(w, 0)) {
            if (e is AssemblyFault) fail('fault $e');
            done = e as AssemblyComplete;
          }
        }
        expect(done, isNotNull, reason: 'frame completes');
        final bytes = utf8.encode(jsonEncode(done!.frame));
        expect(bytes.length, g['logicalFrameBytes'], reason: 'logical byte length matches capture');
        if ((g['logicalFrame'] as Map)['payload'] is! String) {
          expect(jsonEncode(done.frame), jsonEncode(g['logicalFrame']));
        }
        expect(done.deliveryKind, g['options']['deliveryKind']);
      });
    }
    test('reassembly-cases: shuffled order, duplicates and faults', () {
      final g = fx('reassembly-cases');
      final wires = (g['wires'] as List).cast<Map<String, dynamic>>();
      final asm = WireAssembler((f) => true);
      final shuffled = [...wires.reversed, wires.first]; // out of order + duplicate
      AssemblyComplete? done;
      for (final w in shuffled) {
        for (final e in asm.accept(w, 0)) {
          if (e is AssemblyComplete) done = e;
          if (e is AssemblyFault) fail('$e');
        }
      }
      expect(done, isNotNull);
      // checksum corruption is detected
      final asm2 = WireAssembler((f) => true);
      final bad = [for (final w in wires) {...w, 'checksum': {'algorithm': 'crc32', 'value': '00000000'}}];
      final faults = [for (final w in bad) ...asm2.accept(w, 0)].whereType<AssemblyFault>().toList();
      expect(faults.single.reasonCode, 'proto.frameAssemblyChecksumMismatch');
      // invalid payload is the one deterministic fault
      final asm3 = WireAssembler((f) => false);
      final f3 = [for (final w in wires) ...asm3.accept(w, 0)].whereType<AssemblyFault>().single;
      expect(f3.deterministic, isTrue);
      // timeout releases staged bytes
      final asm4 = WireAssembler((f) => true);
      asm4.accept(wires.first, 0);
      expect(asm4.stats.$1, 1);
      final ex = asm4.expire(assemblyTimeoutMs + 1).single as AssemblyFault;
      expect(ex.reasonCode, 'proto.frameAssemblyTimeout');
      expect(asm4.stats, (0, 0));
    });
    test('crc32 matches the reference value', () {
      expect(crc32Hex(utf8.encode('123456789')), 'cbf43926');
    });
  });

  group('handshake (fake socket)', () {
    ReevWsClient make(void Function(FakeChannel, Map<String, dynamic>) h, {int? override}) =>
        ReevWsClient(
            ReevWsConfig(
                uri: Uri.parse('ws://x/ws'), token: 't', clientId: 'cid', protocolVersionOverride: override),
            connector: (u, hdr) async {
              expect(hdr['Authorization'], 'Bearer t');
              expect(u.query, isEmpty, reason: 'token never in the URL');
              return FakeChannel(h);
            });

    test('hello -> initialize order and clientHello shape', () async {
      final seen = <String>[];
      Map<String, dynamic>? init;
      final c = make((ch, m) {
        seen.add(m['method'] as String);
        if (m['method'] == 'v4/hello') ch.push({'id': m['id'], 'result': goodHello()});
        if (m['method'] == 'v4/initialize') {
          init = m['params'] as Map<String, dynamic>;
          ch.push({'id': m['id'], 'result': {'ok': true, 'clientId': 'cid', 'protocolVersion': 3}});
        }
      });
      await c.ensureConnected();
      expect(seen, ['v4/hello', 'v4/initialize']);
      expect(init!['kind'], 'clientHello');
      expect(init!['protocolVersion'], 3);
      expect(init!['clientId'], 'cid');
      expect(c.isReady, isTrue);
      await c.dispose();
    });

    test('server hello with another version -> ReevVersionMismatch, no initialize sent', () async {
      final seen = <String>[];
      final c = make((ch, m) {
        seen.add(m['method'] as String);
        ch.push({'id': m['id'], 'result': goodHello(version: 2)});
      });
      await expectLater(c.ensureConnected(), throwsA(isA<ReevVersionMismatch>()));
      expect(seen, ['v4/hello']);
      expect(c.isReady, isFalse);
    });

    test('initialize versionMismatch error carries supportedVersions; not a recycle', () async {
      final c = make((ch, m) {
        if (m['method'] == 'v4/hello') {
          ch.push({'id': m['id'], 'result': goodHello()});
        } else {
          ch.push({'id': m['id'], 'error': {'code': 'fault.connection.versionMismatch', 'message': 'x',
              'data': {'code': 'fault.connection.versionMismatch', 'supportedVersions': [3, 4]}}});
        }
      }, override: 2);
      try {
        await c.ensureConnected();
        fail('should throw');
      } on ReevVersionMismatch catch (e) {
        expect(e.supportedVersions, [3, 4]);
        expect(e.isRuntimeRecycle, isFalse);
        expect(e.isContentFault, isFalse);
      }
    });

    test('malformed hello -> invalidHello (terminal)', () async {
      final c = make((ch, m) => ch.push({'id': m['id'], 'result': {'kind': 'hello', 'protocolVersion': 3, 'connectionId': ''}}));
      await expectLater(c.ensureConnected(), throwsA(isA<ReevInvalidHello>()));
    });

    test('requestArgs puts a params ARRAY on the wire, request keeps an object', () async {
      final seen = <String, Object?>{};
      final c = make((ch, m) {
        if (m['method'] == 'v4/hello') ch.push({'id': m['id'], 'result': goodHello()});
        if (m['method'] == 'v4/initialize') ch.push({'id': m['id'], 'result': {'ok': true}});
        if (m['method'] == 'host/usage/summary' || m['method'] == 'v4/ping') {
          seen[m['method'] as String] = m['params'];
          ch.push({'id': m['id'], 'result': {}});
        }
      });
      await c.ensureConnected();
      await c.requestArgs('host/usage/summary', [
        {'range': 'all', 'groupBy': 'day'},
      ]);
      await c.request('v4/ping', {});
      expect(seen['host/usage/summary'], [
        {'range': 'all', 'groupBy': 'day'},
      ]);
      expect(seen['v4/ping'], isA<Map>());
      await c.dispose();
    });

    test('socket closed mid-request fails pending with connectionClosed (recycle)', () async {
      late FakeChannel chan;
      final c = make((ch, m) {
        chan = ch;
        if (m['method'] == 'v4/hello') ch.push({'id': m['id'], 'result': goodHello()});
        if (m['method'] == 'v4/initialize') ch.push({'id': m['id'], 'result': {'ok': true}});
      });
      await c.ensureConnected();
      final lost = c.connectionLost.first;
      final r = c.request('v4/ping', {});
      await chan.close();
      await expectLater(r, throwsA(isA<TransportError>().having((e) => e.isRuntimeRecycle, 'recycle', isTrue)));
      expect(await lost, isNotEmpty);
      await c.dispose();
    });
  });
}
