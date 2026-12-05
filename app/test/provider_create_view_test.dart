import 'package:flutter_test/flutter_test.dart';
import 'package:reev_settings/reev_settings.dart' show ProviderDraft;
import 'package:reev_app/shell/provider_hub.dart';

void main() {
  // The host answers a create with {providerId, view}. With no key and no
  // initial model nothing else returns a view, so the nested one is the only
  // way the settings list learns about the new provider.
  test('createProvider returns the view nested in the create reply', () async {
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      if (m == 'host/provider-settings/createPersonalProvider') {
        return {
          'providerId': 'beta',
          'view': {
            'providers': [
              {'providerId': 'alpha', 'providerName': 'Alpha', 'models': []},
              {'providerId': 'beta', 'providerName': 'Beta', 'models': []},
            ],
          },
        };
      }
      return null;
    }

    final (err, view) = await createProvider(
      rpc,
      const ProviderDraft(name: 'Beta', baseUrl: 'https://beta.invalid'),
    );
    expect(err, isNull);
    expect(view, isNotNull, reason: 'a create reply that carries a view is read as null');
    expect([for (final p in providersFromView(view!)) p.id], ['alpha', 'beta']);
  });
}
