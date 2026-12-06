// ConversationRow carries value equality so two rows with the same content
// compare equal. The rows are immutable and rebuilt on every delta, so
// identity equality made every rebuilt row compare unequal to the one it
// replaced. These are the pairs that decide it.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

void main() {
  group('same content compares equal', () {
    final pairs = <String, (ConversationRow, ConversationRow)>{
      'TurnHeaderRow': (
        const TurnHeaderRow('r', turnIndex: 3),
        const TurnHeaderRow('r', turnIndex: 3)
      ),
      'UserInputRow': (
        const UserInputRow('r', text: 'hi', status: SendStatus.pending),
        const UserInputRow('r', text: 'hi', status: SendStatus.pending)
      ),
      'AssistantTextRow': (
        const AssistantTextRow('r', markdown: 'a', timeLabel: '12:01'),
        const AssistantTextRow('r', markdown: 'a', timeLabel: '12:01')
      ),
      'QueuedInputRow': (
        const QueuedInputRow('r', text: 'q'),
        const QueuedInputRow('r', text: 'q')
      ),
      'ReasoningRow': (
        const ReasoningRow('r', text: 't', durationMs: 900, streaming: true),
        const ReasoningRow('r', text: 't', durationMs: 900, streaming: true)
      ),
      'ToolCallRow': (
        const ToolCallRow('r',
            toolName: 'bash', payload: {'output': 'abc', 'status': 'ok'}),
        const ToolCallRow('r',
            toolName: 'bash', payload: {'output': 'abc', 'status': 'ok'})
      ),
      'SubagentRow': (
        const SubagentRow('r', title: 's', workId: 'w1', cancellable: true),
        const SubagentRow('r', title: 's', workId: 'w1', cancellable: true)
      ),
      'ArtifactRow': (
        const ArtifactRow('r', title: 'a'),
        const ArtifactRow('r', title: 'a')
      ),
      'TimelineMarkerRow': (
        const TimelineMarkerRow('r', type: MarkerType.compact, label: 'c'),
        const TimelineMarkerRow('r', type: MarkerType.compact, label: 'c')
      ),
      'UnknownRow': (const UnknownRow('r', 'zz'), const UnknownRow('r', 'zz')),
      'WorkedForRow': (
        const WorkedForRow('r',
            seconds: 12,
            items: [ToolCallRow('t', toolName: 'bash')],
            answered: false),
        const WorkedForRow('r',
            seconds: 12,
            items: [ToolCallRow('t', toolName: 'bash')],
            answered: false)
      ),
    };

    pairs.forEach((name, p) {
      test(name, () {
        expect(p.$1, equals(p.$2));
        expect(p.$1.hashCode, equals(p.$2.hashCode));
      });
    });
  });

  group('a changed rendering field compares unequal', () {
    final pairs = <String, (ConversationRow, ConversationRow)>{
      'TurnHeaderRow.turnIndex': (
        const TurnHeaderRow('r', turnIndex: 1),
        const TurnHeaderRow('r', turnIndex: 2)
      ),
      'UserInputRow.status': (
        const UserInputRow('r', text: 'x'),
        const UserInputRow('r', text: 'x', status: SendStatus.failed)
      ),
      'UserInputRow.origin': (
        const UserInputRow('r', text: 'x'),
        const UserInputRow('r', text: 'x', origin: 'goal')
      ),
      'AssistantTextRow.state': (
        const AssistantTextRow('r', markdown: 'a'),
        const AssistantTextRow('r', markdown: 'a', streaming: true)
      ),
      'AssistantTextRow.timeLabel': (
        const AssistantTextRow('r', markdown: 'a', timeLabel: '12:01'),
        const AssistantTextRow('r', markdown: 'a', timeLabel: '12:02')
      ),
      'QueuedInputRow.text': (
        const QueuedInputRow('r', text: 'a'),
        const QueuedInputRow('r', text: 'b')
      ),
      'ReasoningRow.streaming': (
        const ReasoningRow('r', text: 't'),
        const ReasoningRow('r', text: 't', streaming: true)
      ),
      'ToolCallRow.toolName': (
        const ToolCallRow('r', toolName: 'bash'),
        const ToolCallRow('r', toolName: 'read')
      ),
      'ToolCallRow.running': (
        const ToolCallRow('r', toolName: 'bash'),
        const ToolCallRow('r', toolName: 'bash', running: true)
      ),
      'ToolCallRow.needsAction': (
        const ToolCallRow('r', toolName: 'bash'),
        const ToolCallRow('r', toolName: 'bash', needsAction: true)
      ),
      'SubagentRow.ended': (
        const SubagentRow('r', title: 's'),
        const SubagentRow('r', title: 's', ended: true)
      ),
      'ArtifactRow.title': (
        const ArtifactRow('r', title: 'a'),
        const ArtifactRow('r', title: 'b')
      ),
      'TimelineMarkerRow.label': (
        const TimelineMarkerRow('r', type: MarkerType.compact),
        const TimelineMarkerRow('r', type: MarkerType.compact, label: 'x')
      ),
      'UnknownRow.kind': (
        const UnknownRow('r', 'a'),
        const UnknownRow('r', 'b')
      ),
      'WorkedForRow.end': (
        const WorkedForRow('r', seconds: 1),
        const WorkedForRow('r', seconds: 1, end: WorkedTurnEnd.failed)
      ),
      'WorkedForRow.loadingBlocked': (
        const WorkedForRow('r', seconds: 1),
        const WorkedForRow('r', seconds: 1, loadingBlocked: true)
      ),
      'WorkedForRow.items': (
        const WorkedForRow('r', seconds: 1, items: [ArtifactRow('a', title: 'x')]),
        const WorkedForRow('r', seconds: 1, items: [ArtifactRow('a', title: 'y')])
      ),
    };

    pairs.forEach((name, p) {
      test(name, () => expect(p.$1, isNot(equals(p.$2))));
    });
  });

  test('different row types with the same id are not equal', () {
    expect(const TurnHeaderRow('r', turnIndex: 1),
        isNot(equals(const ArtifactRow('r', title: 'a'))));
  });

  group('ToolCallRow payload fingerprint', () {
    ToolCallRow row(Map<String, Object?> payload) =>
        ToolCallRow('r', toolName: 'bash', payload: payload);

    test('a longer output compares unequal', () {
      expect(row({'output': 'ab'}), isNot(equals(row({'output': 'abc'}))));
    });

    test('the same output length compares equal', () {
      expect(row({'output': 'abc'}), equals(row({'output': 'xyz'})));
    });

    test('status, subLabel and isError each compare unequal', () {
      expect(row({'status': 'running'}), isNot(equals(row({'status': 'ok'}))));
      expect(row({'subLabel': 'a'}), isNot(equals(row({'subLabel': 'b'}))));
      expect(row({'isError': true}), isNot(equals(row({'isError': false}))));
    });

    // Known limit, pinned so it is a decision and not a surprise: a payload key
    // outside the fingerprint compares equal.
    test('a payload key outside the fingerprint compares equal', () {
      expect(row({'output': 'abc', 'input': 1}),
          equals(row({'output': 'abc', 'input': 2})));
    });
  });

  test('WorkedForRow ignores seconds but compares its items', () {
    const a = WorkedForRow('r', seconds: 5);
    const b = WorkedForRow('r', seconds: 99);
    expect(a, equals(b));
    expect(a.hashCode, equals(b.hashCode));

    const inner1 = ToolCallRow('t', toolName: 'bash', payload: {'output': 'a'});
    const inner2 = ToolCallRow('t', toolName: 'bash', payload: {'output': 'ab'});
    expect(const WorkedForRow('r', seconds: 5, items: [inner1]),
        isNot(equals(const WorkedForRow('r', seconds: 5, items: [inner2]))));
  });
}
