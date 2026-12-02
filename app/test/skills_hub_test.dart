import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/screens/conversation_screen.dart'
    show activeComposerBaseProvider;
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_app/shell/skills_hub.dart';
import 'package:reev_state/reev_state.dart';

class _NullTransport implements ConversationTransport {
  @override
  dynamic noSuchMethod(Invocation invocation) =>
      throw UnimplementedError('null transport');
}

void main() {
  test('skillsListProvider maps host/skills/list rows', () async {
    final c = ProviderContainer(overrides: [
      activeComposerBaseProvider.overrideWith((ref) => (
            workspace: const WorkspaceKey('/w'),
            scope: const ComposerScope('ns', 'host', null),
          )),
      hostRpcProvider.overrideWithValue((method, params) async {
        expect(method, 'host/skills/list');
        expect(params['workspacePath'], '/w');
        return {
          'skills': [
            {'id': 'pdf-tools', 'name': 'PDF Tools', 'description': 'PDFs',
             'scope': 'user', 'enabled': true},
            {'id': 'release', 'name': 'Release', 'scope': 'workspace',
             'enabled': false},
            {'id': 'cu', 'name': 'computer-use', 'scope': 'plugin'},
          ],
          'diagnostics': [],
        };
      }),
    ]);
    addTearDown(c.dispose);
    final items = await c.read(skillsListProvider.future);
    expect(items, hasLength(3));
    expect(items![0].id, 'pdf-tools');
    expect(items[0].scope, 'user');
    expect(items[1].enabled, isFalse);
    expect(items[1].scope, 'workspace');
    expect(items[2].scope, 'plugin');
    expect(items[2].enabled, isTrue); // absent != false
  });

  test('skillsListProvider is null without a hub', () async {
    final c = ProviderContainer(overrides: [
      // A non-WS transport: hostRpcProvider yields null, so no hub calls.
      conversationTransportProvider.overrideWithValue(_NullTransport()),
    ]);
    addTearDown(c.dispose);
    expect(await c.read(skillsListProvider.future), isNull);
  });
}
