// ListModels' card answers three things: which models exist, where they come
// from, and which one is current (list-models.tsx: ListModelsToolCallBlock).
// The tool's own `<models>` prose is not one of them, so every case here goes
// through a real display payload rather than the raw lines.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';

void main() {
  final reg = ToolRendererRegistry();
  final ctx = ToolContext(workspacePath: '/ws', l10n: ToolStrings('en'));

  Map<String, Object?> model(
    String providerId,
    String modelId, {
    String? id,
    String? providerLabel,
    int? contextWindow,
    String? disabledReason,
  }) =>
      {
        'id': id ?? '$providerId/$modelId',
        'providerId': providerId,
        'modelId': modelId,
        'reasoningLevels': const <String>[],
        if (providerLabel != null) 'providerLabel': providerLabel,
        if (contextWindow != null) 'contextWindow': contextWindow,
        if (disabledReason != null) 'disabledReason': disabledReason,
      };

  ToolCallRow row(String status,
          {Map<String, Object?>? display, String output = ''}) =>
      ToolCallRow.fromJson({
        'toolCallId': 'm1',
        'toolName': 'ListModels',
        'status': status,
        'input': const <String, Object?>{},
        'output': {
          'text': output,
          if (display != null) 'display': display,
        },
      });

  Map<String, Object?> catalog(List<Map<String, Object?>> models,
          {String? current, bool truncated = false}) =>
      {
        'kind': 'list_models',
        'models': models,
        if (current != null) 'current': current,
        if (truncated) 'truncated': true,
      };

  List<List<String>> sections(ToolCardSpec s) => s.bodyData.cast<List<String>>();

  List<String> bodies(ToolCardSpec s) => sections(s).map((e) => e[1]).toList();

  test('models are grouped under their provider, in the order the host listed them',
      () {
    final s = reg.build(
        row('success',
            display: catalog([
              model('openai', 'gpt-5', providerLabel: 'OpenAI'),
              model('anthropic', 'sonnet-4', providerLabel: 'Anthropic'),
              model('openai', 'gpt-5-mini', providerLabel: 'OpenAI'),
            ])),
        ctx);
    final secs = sections(s);
    expect(secs.length, 2,
        reason: 'two providers means two groups, not one flat list');
    expect(secs[0][0], 'OpenAI',
        reason: 'each group is headed by the provider\'s name');
    expect(secs[1][0], 'Anthropic',
        reason: 'groups keep first-seen order, the catalog is never re-sorted');
    expect(secs[0][1], 'gpt-5\ngpt-5-mini',
        reason: 'a group holds its own models and nothing else');
    expect(secs[1][1], 'sonnet-4');
  });

  test('a provider with no label says the word, never its id', () {
    final s = reg.build(
        row('success',
            display: catalog([
              model('team-7f3a9c22-4b18-4d0e-9a51-2c6d8e1f0b77', 'gpt-5'),
            ])),
        ctx);
    final secs = sections(s);
    expect(secs.single[0], 'Provider',
        reason: 'an unlabelled provider falls back to the word');
    expect(secs.single[1].contains('team-7f3a9c22'), isFalse,
        reason: 'a provider id is a machine handle and never reaches the card');
  });

  test('the current model is the only one marked', () {
    final s = reg.build(
        row('success',
            display: catalog([
              model('openai', 'gpt-5', id: 'a'),
              model('openai', 'gpt-5-mini', id: 'b'),
            ], current: 'b')),
        ctx);
    final lines = bodies(s).single.split('\n');
    expect(lines[0], 'gpt-5', reason: 'the model that is not current is bare');
    expect(lines[1], 'gpt-5-mini \u00b7 current',
        reason: 'the current model carries the catalog\'s own word');
  });

  test('a model\'s context window is read at a glance, not as a token count',
      () {
    final s = reg.build(
        row('success',
            display: catalog([
              model('openai', 'small', contextWindow: 400),
              model('openai', 'big', contextWindow: 512000),
              model('openai', 'huge', contextWindow: 1500000),
            ])),
        ctx);
    final lines = bodies(s).single.split('\n');
    expect(lines[0], 'small \u00b7 400');
    expect(lines[1], 'big \u00b7 512K');
    expect(lines[2], 'huge \u00b7 1.5M');
  });

  test('a disabled model says why it cannot be used', () {
    final s = reg.build(
        row('success',
            display: catalog([
              model('openai', 'gpt-5',
                  contextWindow: 400000, disabledReason: 'no api key'),
            ])),
        ctx);
    expect(bodies(s).single, 'gpt-5 \u00b7 no api key \u00b7 400K',
        reason: 'the reason sits on the row it belongs to');
  });

  test('a truncated catalog says so below the list', () {
    final s = reg.build(
        row('success',
            display: catalog([model('openai', 'gpt-5')], truncated: true)),
        ctx);
    expect(bodies(s).last, 'Not all models are shown',
        reason: 'the truncated note is printed, not swallowed');
  });

  test('the count is the row\'s primary, and it is the list\'s own length', () {
    final s = reg.build(
        row('success',
            display: catalog([
              model('openai', 'gpt-5'),
              model('openai', 'gpt-5-mini'),
            ])),
        ctx);
    expect(s.primaryText, '2 models');
    final one = reg.build(
        row('success', display: catalog([model('openai', 'gpt-5')])), ctx);
    expect(one.primaryText, '1 model',
        reason: 'one model is singular, as the catalog\'s plural writes it');
  });

  test('a host with no models says it there, and opens nothing', () {
    final s = reg.build(row('success', display: catalog(const [])), ctx);
    expect(s.primaryText, 'No models are configured on this host');
    expect(sections(s), isEmpty,
        reason: 'an empty card body is harder to read than no body');
    expect(s.canToggle, isFalse);
  });

  test('a failed call with no display says neither the count nor the empty line',
      () {
    final s = reg.build(
        row('error', output: '{"error":"catalog unavailable"}'), ctx);
    expect(s.primaryText, '',
        reason: 'a count and "no models configured" are both false here');
    expect(sections(s), isEmpty,
        reason: 'the failure is the status badge and the tooltip, not a body');
    expect(s.errorText, contains('catalog unavailable'));
    expect(s.showFailureStatus, isTrue);
  });

  test('a row with no display keeps the tool\'s own lines, envelope removed',
      () {
    final s = reg.build(
        row('success',
            output: '<models count="1">\nopenai/gpt-5 [current]\n</models>'),
        ctx);
    expect(bodies(s).single, 'openai/gpt-5 [current]');
    expect(s.primaryText, '',
        reason: 'without a display there is no count to claim');
  });
}
