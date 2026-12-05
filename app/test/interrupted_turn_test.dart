import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/screens/state_session_controller.dart';
import 'package:reev_app/shell/hub_boot.dart';
import 'package:reev_session_pane/reev_session_pane.dart';
import 'package:reev_state/reev_state.dart';

/// Device finding (f4f0693): force-stop with an approval card pending,
/// relaunch, reopen the session. The engine restores the turn with
/// `control.canStop` still true, so the pane painted a live Working bar and a
/// "Running Terminal" card over a turn that died with the previous process.
const bootMs = 1000000;
final bootedAt = DateTime.fromMillisecondsSinceEpoch(bootMs);

StateSessionController controller({DateTime? boot}) => StateSessionController(
      sessionId: 's1',
      loadOlderFn: () async {},
      stopFn: () async {},
      hubBootedAtFn: boot == null ? null : () => boot,
    );

/// The restored session: one turn, a tool call still marked running, an
/// approval the dead run was waiting on, and the engine's canStop still true.
ConversationState restoredOrphan({required int workStartMs}) =>
    ConversationState(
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
            'canStop': true,
            'activeWorks': [
              {'startedAt': workStartMs},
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
  test('a turn that started before this process settles to interrupted', () {
    final c = controller(boot: bootedAt);
    c.update(restoredOrphan(workStartMs: bootMs - 60000));
    final s = c.state.value;
    // No Working bar, no live stop, no live timer.
    expect(s.running, isFalse);
    expect(s.capabilities.canStop, isFalse);
    // The tool card is no longer "Running".
    final tools = toolRows(s);
    expect(tools, isNotEmpty);
    expect(tools.every((t) => !t.running), isTrue);
    // The approval belonged to the dead run: nothing can answer it now.
    expect(s.permission, isNull);
    c.dispose();
  });

  test('a turn that started after the hub booted stays live', () {
    final c = controller(boot: bootedAt);
    c.update(restoredOrphan(workStartMs: bootMs + 5000));
    final s = c.state.value;
    expect(s.running, isTrue);
    expect(s.capabilities.canStop, isTrue);
    expect(toolRows(s).single.running, isTrue);
    expect(s.permission, isNotNull);
    c.dispose();
  });

  test('without a boot instant (remote hub) nothing is settled', () {
    final c = controller();
    c.update(restoredOrphan(workStartMs: bootMs - 60000));
    final s = c.state.value;
    expect(s.running, isTrue);
    expect(toolRows(s).single.running, isTrue);
    c.dispose();
  });

  test('a snapshot with no active work start is left alone', () {
    final c = controller(boot: bootedAt);
    final st = restoredOrphan(workStartMs: bootMs - 60000);
    // Strip the start anchor: nothing to compare the boot against.
    final snap = st.snapshot!;
    c.update(ConversationState(
      status: st.status,
      snapshot: ConversationSnapshot(
        seq: snap.seq,
        rows: snap.rows,
        rest: {
          'control': {'canStop': true},
          'pendingInteractions': const [],
        },
      ),
    ));
    expect(c.state.value.running, isTrue);
    c.dispose();
  });

  test('the composer settles with the pane for the same orphaned turn', () {
    final c = controller(boot: bootedAt);
    final st = restoredOrphan(workStartMs: bootMs - 60000);
    c.update(st);
    expect(c.state.value.capabilities.canStop, isFalse);
    // Same snapshot, same verdict: Stop, the queue hint and routing go idle.
    expect(composerRunSettled(st.snapshot, bootedAt), isTrue);
    // A turn that started after the hub booted is still live in both.
    final live = restoredOrphan(workStartMs: bootMs + 60000);
    expect(composerRunSettled(live.snapshot, bootedAt), isFalse);
    c.dispose();
  });
}
