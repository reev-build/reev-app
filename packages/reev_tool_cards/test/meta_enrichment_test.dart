// Tool-result meta: a card may gain a detail from it and may not depend on it.
//
// The rule is mechanical, so this file checks it mechanically. Render a row with
// meta and the same row with meta removed: the two must agree on everything the
// row uses to identify itself - kind, label, primary, body, status - and differ
// only in the enrichment. Anything else means the meta path leaked into identity,
// and the row would then look different after a reload of the same result.
//
// The reload case is not "no meta". It is "no meta and the text is all you get",
// which is why there are two arms instead of one: arm A strips the meta and keeps
// the text, arm B strips the meta and truncates the text at the point a budget cut
// lands. Arm A proves the row degrades; arm B proves it degrades for the input the
// app actually has, rather than for the fixture's pristine text. They fail for
// different reasons - A for a meta read that throws or changes a label, B for a
// fallback written against a closing tag or a final line - so a card that passes
// only A has shown it survives, not that it survives correctly.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';

/// The body ListSavedWorkflows writes (saved_workflow_tools.rs:263-296), as the
/// fixture in test/fixtures/rows.json carries it.
const _body = '- deploy (project): Ships the service and tags the release. '
    'When to use: at release time. Args: env (string, required).\n'
    '- review (global): Reviews a diff before a merge. '
    'When to use: before merging anything into main.';

void main() {
  const en = ToolContext(l10n: ToolStrings('en'));
  final reg = ToolRendererRegistry();

  ToolCallRow row({
    Object? meta,
    String text = _body,
    String tool = 'ListSavedWorkflows',
  }) =>
      ToolCallRow.fromJson({
        'toolCallId': 'sw1',
        'toolName': tool,
        'status': 'success',
        'input': <String, Object?>{},
        'output': {'text': text},
        if (meta != null) 'meta': meta,
      });

  ToolCardSpec build(ToolCallRow r) => reg.build(r, en);

  /// Everything the row uses to identify itself, in one comparable value. The
  /// arms and the partial-meta table assert on this, so "only the chip moved"
  /// is a comparison rather than a claim about which fields we remembered.
  List<Object?> identity(ToolCardSpec s) => [
        s.kindLabel,
        s.primaryText,
        s.secondaryText,
        s.bodyKind,
        s.bodyText,
        s.status,
        s.statusLabel,
        s.truncated,
        s.canToggle,
        s.forceLtr,
      ];

  final baseline = build(row());

  test('the tool sends the list, so the chip is the list length', () {
    final s = build(row(meta: {
      'workflows': [
        {'name': 'deploy', 'scope': 'project'},
        {'name': 'review', 'scope': 'global'},
      ],
      'invalid': <Object?>[],
    }));
    expect(s.kindDetail, '2');
    expect(s.kindLabel, 'Saved workflows');
    // Deliberate departure (2026-12-06): the body is a section now, so that a row
    // with a display can draw one row per saved workflow. Without a display it is
    // still the tool's own text, unchanged.
    expect(s.bodyData.cast<List<String>>().single[1], _body);
  });

  test('arm A - meta stripped, text intact: identity unchanged, chip gone', () {
    final withMeta = build(row(meta: {
      'workflows': [
        {'name': 'deploy'},
        {'name': 'review'},
      ],
    }));
    expect(withMeta.kindDetail, '2');
    expect(baseline.kindDetail, isNull);
    expect(identity(withMeta), identity(baseline));
  });

  test('arm B - meta stripped and the body cut mid-entry: the row still reads', () {
    // A cut inside the last entry's prose, which is where a budget cut lands:
    // no closing line, no final newline, a sentence that stops.
    final cut = _body.substring(0, _body.indexOf('before merging anything'));
    final s = build(row(text: cut));
    expect(s.kindDetail, isNull);
    expect(s.kindLabel, 'Saved workflows');
    expect(s.bodyKind, BodyKind.sections);
    expect(s.bodyData.cast<List<String>>().single[1], cut);
    // Nothing about the identity came from the part that was cut away.
    expect(s.primaryText, baseline.primaryText);
    expect(s.status, baseline.status);
  });

  // There is no "meta is present, therefore complete": every field is read
  // through its own shape check, and its absence removes only the detail it
  // would have supplied. The rows that carry no usable list must be
  // byte-identical to the no-meta render, not merely chip-less.
  final partial = <String, Object?>{
    'an empty map': <String, Object?>{},
    'a non-map': 'three',
    'a null list': {'workflows': null},
    'a string where the list belongs': {'workflows': '3'},
    'a number where the list belongs': {'workflows': 3},
    'only the invalid list': {
      'invalid': [
        {'path': '/p/.zcode/workflows/broken.dwf.ts', 'reason': 'parse error'},
      ],
    },
  };

  partial.forEach((label, meta) {
    test('partial meta, $label: the row is the no-meta row', () {
      final s = build(row(meta: meta));
      expect(s.kindDetail, isNull);
      expect(identity(s), identity(baseline));
    });
  });

  test('partial meta, an empty list: 0 is a count, and only the chip moves', () {
    final s = build(row(meta: {'workflows': <Object?>[], 'invalid': <Object?>[]}));
    expect(s.kindDetail, '0');
    expect(identity(s), identity(baseline));
  });

  test('partial meta, entries missing their optional keys: still counted', () {
    final s = build(row(meta: {
      'workflows': [
        {'name': 'deploy'},
        {'name': 'review', 'scope': 'global'},
        {'name': 'audit', 'description': null},
      ],
    }));
    expect(s.kindDetail, '3');
    expect(identity(s), identity(baseline));
  });

  // One consumer, and it is this one. The guard is here because a second builder
  // reaching into the map would not fail anything else: it would just make one
  // more card render differently after a reload. Adding a consumer is a spec
  // change, and a spec change is a change to this test.
  test('meta on a row for another family changes nothing', () {
    const others = ['Read', 'Bash', 'ListModels', 'GetWorkflowRun', 'LS', 'Grep'];
    for (final tool in others) {
      final plain = build(row(tool: tool, text: 'x'));
      final enriched = build(row(
          tool: tool,
          text: 'x',
          meta: {
            'workflows': [1, 2, 3],
            'runs': [1],
            'count': 3,
            'pending_approval': true,
          }));
      expect(enriched.kindDetail, plain.kindDetail, reason: tool);
      expect(identity(enriched), identity(plain), reason: tool);
    }
  });
}
