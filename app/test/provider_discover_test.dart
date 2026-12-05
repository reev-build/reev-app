import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_app/shell/provider_hub.dart';

/// Answers from a per-method table, the same shape the other hub tests use.
class FakeRpc {
  final Map<String, Object?> responses;
  FakeRpc(this.responses);

  HostRpc get fn => (method, params) async => responses[method];
}

void main() {
  test('discovery keeps the metadata the hub receives, field by field',
      () async {
    final rpc = FakeRpc({
      'host/provider-settings/discoverModels': {
        'success': true,
        'models': [
          'bare-id',
          {
            'id': 'gemini-live',
            'contextWindow': 1048576,
            'maxOutputTokens': 8192,
            'input': ['text', 'image', 'document'],
            'output': ['text'],
          },
          {
            'modelId': 'snake-keys',
            'context_length': 200000,
            'max_output_tokens': 4096,
            'inputModalities': ['text'],
          },
          {'id': 'no-metadata'},
        ],
      },
    });

    final items = (await discoverModels(rpc.fn, 'p1'))!;
    expect(items.map((m) => m.id), [
      'bare-id',
      'gemini-live',
      'snake-keys',
      'no-metadata',
    ]);

    // A bare id carries nothing beyond the id.
    expect(items[0].contextWindow, isNull);
    expect(items[0].maxOutputTokens, isNull);
    expect(items[0].inputModalities, isEmpty);

    // camelCase keys, and "document" is the providers' spelling of pdf.
    expect(items[1].contextWindow, 1048576);
    expect(items[1].maxOutputTokens, 8192);
    expect(items[1].inputModalities, ['text', 'image', 'pdf']);
    expect(items[1].inputLabel, 'text, image, document');
    expect(items[1].outputLabel, 'text');

    // snake_case keys are accepted too.
    expect(items[2].contextWindow, 200000);
    expect(items[2].maxOutputTokens, 4096);
    expect(items[2].inputModalities, ['text']);

    // A row with no metadata invents nothing.
    expect(items[3].contextWindow, isNull);
    expect(items[3].maxOutputTokens, isNull);
    expect(items[3].inputModalities, isEmpty);
  });
}
