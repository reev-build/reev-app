import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_app/shell/model_registry_hub.dart';
import 'package:reev_app/shell/provider_hub.dart';

/// The host serves these channels from a positional array
/// (`params: [ ... ]`, services_backend.rs:10-21) whose one element is the
/// payload map the fake above reads; bridge the two.
HostRpcArgs argsOf(HostRpc rpc) => (m, a) async => rpc(
    m,
    a.isNotEmpty && a.first is Map
        ? (a.first as Map).cast<String, dynamic>()
        : const {});

void main() {
  // Two host views feed two catalogs: the settings page reads the provider
  // view, the composer's model picker reads the registry view. A discovery run
  // that re-reads only the first leaves the picker on its old catalog until a
  // restart, so the models show up in settings and nowhere else.
  test('a provider refresh re-reads the picker catalog, not just the settings list',
      () async {
    final calls = <String>[];
    Future<Object?> rpc(String method, Map<String, dynamic> params) async {
      calls.add(method);
      if (method == 'host/provider-settings/getView') {
        return {
          'revision': 1,
          'providers': [
            {
              'providerId': 'acme',
              'providerName': 'Acme',
              'config': {
                'api': {
                  'type': 'openai-chat-completions',
                  'baseUrl': 'https://acme.example',
                },
                'access': {'type': 'api-key', 'apiKeySet': true},
              },
              'models': [
                {'modelId': 'acme-fast-1'},
              ],
            },
          ],
        };
      }
      if (method == 'host/model-selection/getView') {
        return {
          'providers': [
            {
              'providerId': 'acme',
              'providerName': 'Acme',
              'models': [
                {'modelId': 'acme-fast-1'},
              ],
            },
          ],
        };
      }
      return null;
    }

    final container = ProviderContainer(
      overrides: [
        hostRpcProvider.overrideWithValue(rpc),
        // The provider-auth controller the catalog refresh goes through reads
        // the positional transport too (host_services.dart:20); same fake.
        hostRpcArgsProvider.overrideWith((_) => argsOf(rpc)),
      ],
    );
    addTearDown(container.dispose);

    int reads(String method) => calls.where((c) => c == method).length;

    expect(await container.read(providersListProvider.future), isNotEmpty);
    expect(await container.read(registryModelCatalogProvider.future), isNotNull);
    expect(reads('host/provider-settings/getView'), 1);
    expect(reads('host/model-selection/getView'), 1);

    refreshProviderCatalog(container);

    expect(await container.read(providersListProvider.future), isNotEmpty);
    expect(
      await container.read(registryModelCatalogProvider.future),
      isNotNull,
    );
    expect(reads('host/provider-settings/getView'), 2,
        reason: 'the settings list re-reads after a provider refresh');
    expect(reads('host/model-selection/getView'), 2,
        reason: 'the picker catalog must re-read too, or a discovered model '
            'appears in settings and never in the composer');
  });
}
