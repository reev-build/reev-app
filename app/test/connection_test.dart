import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/connection.dart';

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
}
