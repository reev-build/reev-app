import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/hub_native.dart';

void main() {
  test('hubStartConfig: in-proc Rust agent, node supervisor off (NODE=0)', () {
    final c = hubStartConfig(
        filesDir: '/data/files', cacheDir: '/data/cache', workspaceDir: '/data/files/workspace');
    expect(c['filesDir'], '/data/files');
    expect(c['cacheDir'], '/data/cache');
    expect(c['workspace'], '/data/files/workspace');
    expect(c['startNode'], isFalse);
    expect(c['agentMode'], 'inproc');
    expect(c['nativeDir'], '/data/files');
  });

  test('HubStartInfo wsUri is loopback with the negotiated port', () {
    const info = HubStartInfo(port: 41234, token: 'abc');
    expect(info.wsUri.toString(), 'ws://127.0.0.1:41234');
  });
}
