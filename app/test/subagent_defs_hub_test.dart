import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_app/shell/subagent_defs_hub.dart';
import 'support/strict_host.dart';

void main() {
  test('model choices read reasoning levels from config.optionSpecs', () async {
    final c = ProviderContainer(overrides: [
      ...strictHostOverrides((method, params) async {
        expect(method, 'host/model-selection/getView');
        return {
          'providers': [
            {
              'providerId': 'zcode',
              'providerName': 'ZCode',
              'models': [
                {
                  'modelId': 'opus',
                  'config': {
                    'displayName': 'Opus',
                    'optionSpecs': {
                      'reasoningLevel': {'values': ['low', 'high']},
                    },
                  },
                },
                {'modelId': 'haiku', 'config': {}},
              ],
            },
          ],
        };
      }),
    ]);
    final m = await c.read(subagentModelChoicesProvider.future);
    expect(m.length, 2);
    expect(m[0].label, 'Opus');
    expect([for (final l in m[0].levels) l.value], ['low', 'high']);
    expect(m[0].pickDefaultLevel(), 'low');
    expect(m[1].levels, isEmpty);
  });

}
