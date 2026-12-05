import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/screens/state_session_controller.dart';
import 'package:reev_app/shell/hub_boot.dart';
import 'package:reev_session_pane/reev_session_pane.dart';
import 'package:reev_state/reev_state.dart';

/// The foreground service lets the hub outlive the app, so on relaunch the pane reattaches to a hub
/// that is still running the turn. The old rule compared the turn's start against APP start and called
/// every such turn stale: the hub said running, the pane overrode it and showed stopped, and a pending
/// approval was nulled while the run still waited on it.
///
/// The rule now: nothing renders as running or as settled until the server acks, and after the ack the
/// server's `control.phase` is the only input. There is no clock in the client and no local override.
StateSessionController controller() => StateSessionController(
      sessionId: 's1',
      loadOlderFn: () async {},
      stopFn: () async {},
    );

/// A session the hub is running right now: one turn, a tool call in flight, an approval the run is
/// waiting on, `control.canStop` true and phase running.
ConversationState runningSession() => ConversationState(
      status: ConversationStatus.live,
      snapshot: ConversationSnapshot(
        seq: 1,
        rows: RowsWindow(window: <Row>[
          {'rowId': 1, 'kind': 'turnHeader', 'turnId': 't1'},
          {'rowId': 2, 'kind': 'userInput', 'text': 'run it', 'turnId': 't1'},
          {
            'rowId': 3,
            'kind': 'toolCall',
            'toolCallId': 'tc1',
            'toolName': 'Terminal',
            'status': 'running',
            'input': {'command': 'echo leak-check'},
            'turnId': 't1',
          },
          {'rowId': 4, 'kind': 'assistantText', 'text': 'I will run it.', 'turnId': 't1'},
        ], totalCount: 4),
        rest: {
          'control': {
            'phase': 'running',
            'canStop': true,
            'activeWorks': [
              {'startedAt': 900000},
            ],
          },
          'pendingInteractions': [
            {
              'interactionId': 'i1',
              'kind': 'permission',
              'payload': {
                'kind': 'permission',
                'toolName': 'Terminal',
                'summary': 'Run a Bash command',
                'options': [
                  {'optionId': 'allowOnce', 'label': 'Allow once', 'kind': 'allowOnce'},
                  {'optionId': 'deny', 'label': 'Deny', 'kind': 'deny'},
                ],
              },
            },
          ],
        },
      ),
    );

/// Tool rows live inside the turn's Worked group once it has a tool call.
List<ToolCallRow> toolRows(SessionPaneState s) => [
      for (final r in s.rows)
        if (r is ToolCallRow) r
        else if (r is WorkedForRow)
          for (final i in r.items)
            if (i is ToolCallRow) i,
    ];

void main() {
  test('a turn the hub is still running renders as running after the ack', () {
    final c = controller();
    c.update(runningSession());
    final s = c.state.value;
    // The hub said running; nothing local overrides it - however long ago the turn started.
    expect(s.running, isTrue);
    expect(s.capabilities.canStop, isTrue);
    expect(toolRows(s).single.running, isTrue);
    expect(s.permission, isNotNull, reason: 'the run is waiting on this approval');
    expect(conversationRunning(runningSession().snapshot), isTrue);
    expect(composerRunSettled(runningSession().snapshot), isFalse);
    c.dispose();
  });

  test('before the ack nothing is running and nothing is settled', () {
    final c = controller();
    // The repository starts from an empty state and is only filled by the subscribe ack, so a cold open
    // looks exactly like this: connecting, with no snapshot to believe.
    c.update(const ConversationState(status: ConversationStatus.connecting));
    final s = c.state.value;
    expect(s.running, isFalse);
    expect(s.capabilities.canStop, isFalse);
    expect(s.connecting, isTrue);
    expect(composerRunSettled(null), isFalse, reason: 'the composer must not claim settled either');
    c.dispose();
  });

  test('an acked idle snapshot is settled and not running', () {
    final c = controller();
    final live = runningSession();
    final snap = live.snapshot!;
    final idle = ConversationState(
      status: live.status,
      snapshot: ConversationSnapshot(
        seq: snap.seq,
        rows: snap.rows,
        rest: {
          'control': {'phase': 'idle', 'canStop': false, 'activeWorks': const []},
          'pendingInteractions': const [],
        },
      ),
    );
    c.update(idle);
    expect(c.state.value.running, isFalse);
    expect(c.state.value.capabilities.canStop, isFalse);
    expect(composerRunSettled(idle.snapshot), isTrue);
    c.dispose();
  });

  test('the pane and the composer read the same server field', () {
    final c = controller();
    c.update(runningSession());
    final snap = c.state.value;
    expect(snap.running, conversationRunning(runningSession().snapshot));
    expect(composerRunSettled(runningSession().snapshot), !snap.running);
    c.dispose();
  });
}
