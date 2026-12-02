import 'package:flutter_test/flutter_test.dart';
import 'package:reev_session_pane/src/logic/trajectory_model.dart';

TrajectoryMessage msg(String role, String text) =>
    TrajectoryMessage(role: role, parts: [TrajectoryTextPart(text)]);

void main() {
  group('resolveTrajectoryTimelineItems', () {
    test('first main call keeps full context, later calls keep only the delta',
        () {
      final first = TrajectoryRecord(
        requestId: 'r1',
        requestMessages: [msg('system', 'sys'), msg('user', 'u1')],
      );
      final second = TrajectoryRecord(
        requestId: 'r2',
        requestMessages: [
          msg('system', 'sys'),
          msg('user', 'u1'),
          msg('assistant', 'a1'),
          msg('user', 'u2'),
        ],
      );
      final items = resolveTrajectoryTimelineItems([first, second]);
      expect(items.length, 2);
      expect(items[0].key, 'r1:0');
      expect(items[0].inputMessages.map((m) => m.role), ['system', 'user']);
      // delta drops the previous conversation AND the assistant reply.
      expect(items[1].inputMessages.map((m) => m.role), ['user']);
      expect(
          (items[1].inputMessages.single.parts.single as TrajectoryTextPart)
              .text,
          'u2');
    });

    test('subagent uses the delta, sidecar keeps its own prompt', () {
      final main1 = TrajectoryRecord(
        requestId: 'm1',
        requestMessages: [msg('user', 'u1')],
      );
      final sidecar = TrajectoryRecord(
        requestId: 's1',
        callSourceKind: 'sidecar',
        requestMessages: [msg('user', 'title prompt')],
      );
      final main2 = TrajectoryRecord(
        requestId: 'm2',
        requestMessages: [msg('user', 'u1'), msg('user', 'u2')],
      );
      final items =
          resolveTrajectoryTimelineItems([main1, sidecar, main2]);
      expect(
          (items[1].inputMessages.single.parts.single as TrajectoryTextPart)
              .text,
          'title prompt');
      // sidecar does not advance the main conversation delta.
      expect(items[2].inputMessages.length, 1);
      expect(
          (items[2].inputMessages.single.parts.single as TrajectoryTextPart)
              .text,
          'u2');
    });

    test('shrinking history shows the full new context (compact)', () {
      final main1 = TrajectoryRecord(
        requestId: 'm1',
        requestMessages: [msg('user', 'u1'), msg('user', 'u2')],
      );
      final compacted = TrajectoryRecord(
        requestId: 'm2',
        requestMessages: [msg('system', 'summary')],
      );
      final items = resolveTrajectoryTimelineItems([main1, compacted]);
      expect(items[1].inputMessages.length, 1);
      expect(items[1].inputMessages.single.role, 'system');
    });
  });

  group('summarizeTrajectoryRecords', () {
    test('sums total tokens and dedupes models', () {
      final summary = summarizeTrajectoryRecords([
        const TrajectoryRecord(
            requestId: 'a',
            requestMessages: [],
            modelId: 'm1',
            usage: TrajectoryUsage(totalTokens: 100)),
        const TrajectoryRecord(
            requestId: 'b',
            requestMessages: [],
            modelId: 'm1',
            usage: TrajectoryUsage(totalTokens: 250)),
        const TrajectoryRecord(
            requestId: 'c', requestMessages: [], modelId: 'm2'),
      ]);
      expect(summary.totalTokens, 350);
      expect(summary.models, ['m1', 'm2']);
    });
  });

  group('formats', () {
    test('clock time is zero-padded local time, unparseable passes through',
        () {
      // No offset: parsed as local, so the expectation is TZ-independent.
      expect(formatTrajectoryClockTime('2026-01-05T14:03:04'), '14:03:04');
      expect(formatTrajectoryClockTime('not a date'), 'not a date');
    });

    test('duration: ms below a second, fixed decimals above', () {
      expect(formatTrajectoryDuration(842), '842ms');
      expect(formatTrajectoryDuration(1234), '1.23s');
      expect(formatTrajectoryDuration(9999), '10.00s');
      expect(formatTrajectoryDuration(12345), '12.3s');
    });

    test('value: strings pass through, maps pretty-print, null is empty', () {
      expect(formatTrajectoryValue('x'), 'x');
      expect(formatTrajectoryValue({'a': 1}), '{\n  "a": 1\n}');
      expect(formatTrajectoryValue(null), '');
    });
  });

  group('trajectorySearchText', () {
    test('covers roles, text, tool names, ids and payloads', () {
      const record = TrajectoryRecord(
        requestId: 'req-9',
        modelId: 'z-2',
        requestMessages: [
          TrajectoryMessage(role: 'user', parts: [
            TrajectoryTextPart('find the bug'),
            TrajectoryToolCallPart(
                toolCallId: 'call_1',
                toolName: 'Read',
                input: {'path': 'main.dart'}),
          ]),
        ],
        responseMessage: TrajectoryMessage(role: 'assistant', parts: [
          TrajectoryReasoningPart('thinking about it'),
          TrajectoryToolResultPart(
              toolCallId: 'call_1', toolName: 'Read', output: 'file body'),
        ]),
      );
      final text = trajectorySearchText(record);
      for (final needle in [
        'req-9',
        'z-2',
        'user',
        'find the bug',
        'Read',
        'call_1',
        'main.dart',
        'thinking about it',
        'file body',
      ]) {
        expect(text, contains(needle), reason: needle);
      }
    });
  });
}
