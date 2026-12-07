// A settled tool row carries its arguments as `inputText`, not as an `input`
// map. The host builds the row that way (reev-protocol v4_bridge.rs:304-306:
// "inputText": d["input"].to_string(), no "input" key), so a row decoded with
// only `input` handed every builder an empty map and Read/Write/Edit drew their
// kind label with no path, no file chip and no diff.
//
// The reference recovers the arguments from inputText when input is missing
// (v4/toolCallRowAdapter.ts:36-56 @82a618d4, resolveToolInputPreview); the port had only
// the streaming half of that, inside effectiveInput. These tests pin the
// settled half against rows in the host's own shape.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';

void main() {
  const ctx = ToolContext(workspacePath: '/w');
  final reg = ToolRendererRegistry();

  ToolCardSpec specFor(Map<String, Object?> row) =>
      reg.build(ToolCallRow.fromJson(row), ctx);

  test('Read: the path arrives from inputText and shows without expanding', () {
    final s = specFor({
      'kind': 'toolCall',
      'toolCallId': 'c1',
      'toolName': 'Read',
      'status': 'success',
      'inputText': '{"file_path":"/w/app/lib/main.dart"}',
      'output': {'text': 'void main() {}'},
    });
    expect(s.primaryText, 'main.dart');
    // Intent, not a snapshot: the chip shows the file, the secondary shows its
    // directory RELATIVE to the workspace. It used to print the raw absolute
    // path ('/w/app/lib/'), which is the app leaking its own filesystem into
    // the transcript, and an Edit card for the same file printed 'app/lib'.
    expect(s.secondaryText, 'app/lib/');
    expect(s.fileChip, isTrue);
    // The original read card has no body and no toggle.
    expect(s.bodyKind, BodyKind.none);
    expect(s.canToggle, isFalse);
  });

  test('Edit: a real diff is derived from old_string/new_string', () {
    final s = specFor({
      'kind': 'toolCall',
      'toolCallId': 'c2',
      'toolName': 'Edit',
      'status': 'success',
      'inputText':
          '{"file_path":"/w/app/lib/main.dart","old_string":"a\\nb","new_string":"a\\nc\\nd"}',
    });
    expect(s.primaryText, 'main.dart');
    expect(s.bodyKind, BodyKind.diff);
    // Three added lines (a, c, d) against two removed (a, b): the card's own
    // fallback counts them from the strings when no structured display exists.
    expect(s.diffCount, '+3 -2');
    expect(s.bodyData, hasLength(1));
    final hunk = s.bodyData.single as DiffHunk;
    expect(hunk.lines, ['-a', '-b', '+a', '+c', '+d']);
  });

  test('Write: the file name arrives from inputText', () {
    final s = specFor({
      'kind': 'toolCall',
      'toolCallId': 'c3',
      'toolName': 'Write',
      'status': 'success',
      'inputText':
          '{"file_path":"/w/app/lib/notes.md","content":"# hi\\nthere"}',
    });
    expect(s.primaryText, 'notes.md');
  });

  test('an explicit input map still wins over inputText', () {
    final s = specFor({
      'kind': 'toolCall',
      'toolCallId': 'c4',
      'toolName': 'Read',
      'status': 'success',
      'input': {'file_path': '/w/from-map.dart'},
      'inputText': '{"file_path":"/w/from-text.dart"}',
    });
    expect(s.primaryText, 'from-map.dart');
  });

  test('unparseable inputText leaves the card as it was, never throws', () {
    final s = specFor({
      'kind': 'toolCall',
      'toolCallId': 'c5',
      'toolName': 'Read',
      'status': 'error',
      'inputText': '{"file_path": "/w/half',
    });
    expect(s.primaryText, '');
    expect(s.bodyKind, BodyKind.none);
  });
}
