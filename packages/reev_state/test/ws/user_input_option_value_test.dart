import 'package:reev_state/reev_state.dart';
import 'package:test/test.dart';

/// A question's options reach the client from the AskUserQuestion adapter, which writes a label and
/// a description and no value. The card keys a pick by value, so an option with no value used to
/// share the empty string with every other option: a tap recorded '', Submit looked satisfied, and
/// the answer came back as an empty string that read like a choice. These two cases are the shape
/// that happened and the shape that must not change.
void main() {
  PendingInteraction? parse(List<Map<String, dynamic>> options) => PendingInteraction.tryParse({
        'interactionId': 'i1',
        'kind': 'userInput',
        'payload': {
          'kind': 'userInput',
          'toolName': 'AskUserQuestion',
          'questions': [
            {
              'question': 'Which library should we use for date formatting?',
              'header': 'Library',
              'options': options,
              'multiSelect': false,
            }
          ],
        },
      });

  test('an option with no value parses to its label, not to the empty string', () {
    final p = parse([
      {'label': 'chrono', 'description': 'chrono'},
      {'label': 'time', 'description': 'time'},
    ]);
    expect(p, isNotNull);
    final values = p!.questions.single.options.map((o) => o.value).toList();
    expect(values, ['chrono', 'time']);
    expect(values.toSet().length, 2, reason: 'options must stay distinguishable, or every pick collapses onto one value');
    expect(values.every((v) => v.isNotEmpty), isTrue, reason: 'an empty value is not an answer');
  });

  test('an option that carries a value keeps it', () {
    final p = parse([
      {'value': 'v-chrono', 'label': 'chrono', 'description': 'chrono'},
      {'value': 'v-time', 'label': 'time', 'description': 'time'},
    ]);
    expect(p!.questions.single.options.map((o) => o.value).toList(), ['v-chrono', 'v-time']);
  });
}
