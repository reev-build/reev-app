import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/connection.dart';
import 'package:reev_app/shell/connection_store.dart';
import 'package:reev_state/reev_state.dart' show MemoryKvStore;

void main() {
  test('relay v2 link detected', () {
    expect(parseServerUrl('https://x.example/remote/v4?sid=abc&name=n'),
        isA<ConnectRelayUnsupported>());
  });
  test('direct urls', () {
    expect((parseServerUrl('https://h:8443/ws') as ConnectOk).uri.scheme, 'wss');
    expect((parseServerUrl('ws://10.0.0.2:7000') as ConnectOk).uri.scheme, 'ws');
    expect(parseServerUrl('nonsense'), isA<ConnectInvalid>());
    expect(parseServerUrl('ftp://h/x'), isA<ConnectInvalid>());
  });

  group('embedded build never keeps a loopback connection', () {
    final local = HubConnection(uri: Uri.parse('ws://127.0.0.1:41234'), token: 't', clientId: 'c');
    final remote = HubConnection(uri: Uri.parse('wss://hub.example.com/ws'), token: 't', clientId: 'c');

    test('a stale loopback connection in prefs is dropped on load and removed', () {
      final kv = MemoryKvStore();
      ConnectionRepository(kv).save(local); // written by an older build / path
      final repo = ConnectionRepository(kv, embeddedLocal: true);
      expect(repo.load(), isNull);
      expect(kv.getItem(ConnectionRepository.key), isNull);
    });

    test('save ignores loopback; remote servers still persist', () {
      final repo = ConnectionRepository(MemoryKvStore(), embeddedLocal: true);
      repo.save(local);
      expect(repo.load(), isNull);
      repo.save(remote);
      expect(repo.load()?.uri, remote.uri);
    });

    test('non-embedded builds keep loopback connections (desktop dev)', () {
      final repo = ConnectionRepository(MemoryKvStore());
      repo.save(local);
      expect(repo.load()?.uri, local.uri);
    });
  });
}
