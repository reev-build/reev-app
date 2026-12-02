import 'package:flutter/widgets.dart' show SizedBox;
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_app/shell/subagent_limits.dart';

void main() {
  test('parse clamps to 1..16 and defaults to 4', () {
    expect(parseSubagentMaxConcurrent(null), 4);
    expect(parseSubagentMaxConcurrent('abc'), 4);
    expect(parseSubagentMaxConcurrent('0'), 1);
    expect(parseSubagentMaxConcurrent('99'), 16);
    expect(parseSubagentMaxConcurrent('7'), 7);
  });

  testWidgets('push sends only maxConcurrent through the hub rpc', (t) async {
    final calls = <(String, Map<String, dynamic>)>[];
    late WidgetRef w;
    await t.pumpWidget(ProviderScope(
      overrides: [
        hostRpcProvider.overrideWithValue((m, p) async {
          calls.add((m, p));
          return null;
        }),
        subagentMaxConcurrentProvider.overrideWith((_) => 9),
      ],
      child: Consumer(builder: (c, ref, _) {
        w = ref;
        return const SizedBox();
      }),
    ));
    expect(await pushSubagentLimits(w), isTrue);
    expect(calls.single.$1, subagentSetLimitsMethod);
    expect(calls.single.$2, {'maxConcurrent': 9});
  });

  testWidgets('no rpc or a failing rpc reports false, never throws', (t) async {
    late WidgetRef w;
    await t.pumpWidget(ProviderScope(
      overrides: [hostRpcProvider.overrideWithValue(null)],
      child: Consumer(builder: (c, ref, _) {
        w = ref;
        return const SizedBox();
      }),
    ));
    expect(await pushSubagentLimits(w), isFalse);
    await t.pumpWidget(ProviderScope(
      overrides: [
        hostRpcProvider.overrideWithValue((m, p) async => throw StateError('x'))
      ],
      child: Consumer(builder: (c, ref, _) {
        w = ref;
        return const SizedBox();
      }),
    ));
    expect(await pushSubagentLimits(w), isFalse);
  });
}
