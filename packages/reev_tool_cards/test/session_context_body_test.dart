// The session-context card shows the records, not the envelope.
//
// The tool returns {status, ..., content}, and content is itself a JSON string
// holding the records (session_context.rs:846-866). Rendering the envelope
// shows the user braces and an escaped quoted blob, which looks like a working
// card and tells them nothing.
import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';

ToolCallRow rowWith(String? output) => ToolCallRow.fromJson({
      'toolCallId': 'c1',
      'toolName': 'ReadSessionContext',
      'status': 'success',
      'input': {'query': 'deploy', 'sessionId': 's1'},
      if (output != null) 'output': {'text': output},
    });

/// The Result section's text. The card draws two labelled sections now (Query,
/// Result - read-session-context.tsx), so the body is no longer one string.
String? bodyOf(ToolCallRow r) {
  final spec = ToolRendererRegistry()
      .build(r, const ToolContext(workspacePath: '/ws'));
  for (final sec in spec.bodyData.cast<List<String>>()) {
    if (sec[0] == 'Result') return sec[1];
  }
  return null;
}

void main() {
  test('the body is the records, not the envelope', () {
    final inner = {
      'coverage': 'archived only',
      'records': [
        {'id': 'm1', 'role': 'user', 'text': 'how do I deploy the worker'},
        {'id': 'm2', 'role': 'assistant', 'text': 'run the release script'},
      ],
    };
    final out = jsonEncode({
      'status': 'success',
      'sessionId': 's1',
      'strategy': 'topic',
      'query': 'deploy',
      'source': 'local',
      'content': jsonEncode(inner),
      'messageCount': 12,
      'selectedMessageCount': 2,
      'truncated': false,
      'references': [
        {'messageId': 'm1'},
        {'messageId': 'm2'}
      ],
    });
    final body = bodyOf(rowWith(out))!;
    expect(body, contains('user: how do I deploy the worker'));
    expect(body, contains('assistant: run the release script'));
    expect(body, isNot(contains('"content"')));
    expect(body, isNot(contains('selectedMessageCount')));
  });

  test('an envelope that does not parse falls back to the raw text', () {
    const raw = 'not json at all';
    expect(bodyOf(rowWith(raw)), raw);
  });

  test('a content that is not a record envelope falls back too', () {
    final out = jsonEncode({'status': 'failed', 'content': 'Failed to read persisted session history.'});
    expect(bodyOf(rowWith(out)), out);
  });

  test('the fixture renders the same way', () {
    final d = jsonDecode(File('test/fixtures/rows.json').readAsStringSync())
        as Map<String, dynamic>;
    final row = ToolCallRow.fromJson(
        (d['session_context'] as Map).cast<String, Object?>());
    final body = bodyOf(row)!;
    expect(body, contains('user: how do I deploy the worker'));
    expect(body, isNot(contains('"content"')));
  });
}
