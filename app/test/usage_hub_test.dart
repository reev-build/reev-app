import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_app/shell/usage_hub.dart';
import 'package:reev_state/reev_state.dart' as rs;

void main() {
  test('usage summary is called with an argument ARRAY holding one object', () async {
    String? method;
    // Two calls now, one per grouping: the store groups by a single dimension
    // per call, so the page asks for the day series and then the model shares.
    final sentCalls = <Object?>[];
    final c = ProviderContainer(overrides: [
      hostRpcArgsProvider.overrideWith((_) => (m, args) async {
            method = m;
            sentCalls.add(args);
            return {
              'total': {'calls': 0},
              'groups': [],
            };
          }),
    ]);
    addTearDown(c.dispose);
    final v = await c.read(usageSummaryProvider.future);
    expect(method, 'host/usage/summary');
    expect(sentCalls, hasLength(2));
    for (final sent in sentCalls) {
      expect(sent, isA<List>());
      expect(sent, hasLength(1));
      expect((sent as List).single, isA<Map>());
    }
    expect(sentCalls[0], [
      {'range': 'all', 'groupBy': 'day'},
    ]);
    expect(sentCalls[1], [
      {'range': 'all', 'groupBy': 'model'},
    ]);
    expect(v!.snapshot, isNull); // empty store: ready, no snapshot
  });

  test('unavailable store surfaces as a clean error, not a crash or a false empty', () async {
    final c = ProviderContainer(overrides: [
      hostRpcArgsProvider.overrideWith((_) => (m, args) async {
            throw const rs.TransportError(
                rs.TransportErrorKind.other, 'usage store unavailable: usage store unavailable');
          }),
    ]);
    addTearDown(c.dispose);
    await expectLater(
      c.read(usageSummaryProvider.future),
      throwsA(isA<Exception>().having((e) => '$e', 'text', 'Exception: usage store unavailable')),
    );
  });
}
