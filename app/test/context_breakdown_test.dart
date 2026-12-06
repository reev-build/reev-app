import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/context_breakdown_hub.dart';

/// The popup's rule, pinned without a widget: draw what the hub sent, in the
/// reference's order, and mark a source "unavailable" instead of printing a
/// zero the hub never sent.
void main() {
  Map<String, Object?> answer({Map<String, Object?>? breakdown}) => {
        'estimatedTokens': 4200,
        'contextWindow': 200000,
        'usedPct': 2,
        'compactAtTokens': 166000,
        'messageCount': 12,
        'breakdown': breakdown ??
            {
              'summary': 0,
              'memoryInstructions': 900,
              'messages': 3300,
              'system': 1500,
              'tools': 7000,
            },
        'countedInEstimate': ['summary', 'memoryInstructions', 'messages'],
        'outsideEstimate': ['system', 'tools'],
      };

  test('rows come in the reference order and keep the hub numbers', () {
    final b = parseContextBreakdown(answer())!;
    expect(b.rows.map((r) => r.key).toList(), contextBreakdownOrder);
    final byKey = {for (final r in b.rows) r.key: r.tokens};
    expect(byKey['messages'], 3300);
    expect(byKey['system'], 1500);
    expect(byKey['tools'], 7000);
    expect(b.countedKeys, ['summary', 'memoryInstructions', 'messages']);
    expect(b.outsideKeys, ['system', 'tools']);
    expect(b.compactAtTokens, 166000);
  });

  test('a source the hub did not send is unavailable, not zero', () {
    final b = parseContextBreakdown(answer(breakdown: {
      'summary': 0,
      'messages': 3300,
      // system, tools, memoryInstructions absent
    }))!;
    final byKey = {for (final r in b.rows) r.key: r.tokens};
    expect(byKey['messages'], 3300);
    expect(byKey['summary'], 0, reason: 'a zero the hub DID send stays a zero');
    expect(byKey['system'], isNull);
    expect(byKey['tools'], isNull);
    expect(byKey['memoryInstructions'], isNull);
  });

  test('the two sources we cannot fill are always unavailable', () {
    final b = parseContextBreakdown(answer())!;
    final byKey = {for (final r in b.rows) r.key: r.tokens};
    expect(byKey['meta_user_context'], isNull);
    expect(byKey['tool_prompt'], isNull);
  });

  test('a malformed or failed answer is null, which the popup draws as one line', () {
    expect(parseContextBreakdown(null), isNull);
    expect(parseContextBreakdown({'error': 'nope'}), isNull);
    expect(parseContextBreakdown({'breakdown': {'messages': 1}}), isNull,
        reason: 'no estimatedTokens/contextWindow means we cannot draw a total');
  });

  test('no hub means the tap returns null rather than throwing', () async {
    final fn = contextBreakdownFn(null, 's1');
    expect(await fn(), isNull);
  });
}
