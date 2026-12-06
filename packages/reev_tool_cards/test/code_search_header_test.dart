// The code-search card reads its counts out of the header line.
//
// CodeSearch returns text: a header of the form
//   CodeSearch "<query>" (<mode>): N result(s) from F files / C chunks
// followed by per-file blocks (semantic.rs:978-996). The structured results
// live in meta, but ToolCallRow carries no meta, so the card parses the header
// with two regexes. This pins them to the real header, so a change to the
// wording on either side fails here rather than silently dropping the counts.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';

ToolCallRow row(String output) => ToolCallRow.fromJson({
      'toolCallId': 'c1',
      'toolName': 'CodeSearch',
      'status': 'success',
      'input': {'query': 'where is the user login handled', 'mode': 'semantic'},
      'output': {'text': output},
    });

String secondary(String output) => ToolRendererRegistry()
    .build(row(output), const ToolContext(workspacePath: '/ws'))
    .secondaryText!;

void main() {
  // The exact header semantic.rs writes, including "result(s)" and the plural
  // "files" on a count of one.
  const header = 'CodeSearch "where is the user login handled" (semantic): '
      '2 result(s) from 1 files / 12 chunks\n\n   src/auth/login.rs:41-58\n'
      '    41: fn verify_token(token: &str) -> bool {';

  test('the counts come off the real header', () {
    final s = secondary(header);
    expect(s, contains('2 results'));
    expect(s, contains('1 file'));
  });

  test('a no-results body still renders the query', () {
    const empty = 'CodeSearch "nothing" (semantic): 0 result(s) from 0 files / '
        '0 chunks\nNo results. Try other keywords.';
    final s = secondary(empty);
    expect(s, contains('0 results'));
    expect(s, contains('0 files'));
  });
}
