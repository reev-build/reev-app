import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/provider_hub.dart';

void main() {
  test('patchModelConfig sends exactly the keys it was given', () async {
    final calls = <String, Object?>{};
    Future<Object?> rpc(String method, Map<String, dynamic> params) async {
      calls['method'] = method;
      calls['params'] = params;
      return {'success': true};
    }

    await patchModelConfig(rpc, 'p1', 'm1', {'contextWindow': 32000});
    expect(calls['method'], 'host/provider-settings/setPersonalModelConfig');
    expect(calls['params'], {
      'args': [
        'p1',
        'm1',
        {'contextWindow': 32000},
      ],
    });
  });
}
