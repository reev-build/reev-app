// The status panel's Plans section, from the controller: which settled rows
// become plans, in what order, and what the capsule says.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/screens/state_session_controller.dart';
import 'package:reev_state/reev_state.dart';

StateSessionController controller() => StateSessionController(
      sessionId: 's1',
      loadOlderFn: () async {},
      stopFn: () async {},
    );

ConversationState stateWith(List<Row> rows) => ConversationState(
      status: ConversationStatus.live,
      snapshot: ConversationSnapshot(
        seq: 1,
        rows: RowsWindow(window: rows, totalCount: rows.length),
        rest: {
          'control': {'canStop': true},
        },
      ),
    );

Map<String, dynamic> planRow(int id, String status, String plan) => {
      'rowId': id,
      'kind': 'toolCall',
      'toolName': 'ExitPlanMode',
      'toolCallId': 'tc$id',
      'status': status,
      'input': {'plan': plan},
      'turnId': 't1',
    };

void main() {
  test('settled plans reach the panel newest first, with their titles', () {
    final c = controller();
    c.update(stateWith([
      {'rowId': 1, 'kind': 'turnHeader', 'turnId': 't1'},
      planRow(2, 'success', '# Older plan\n\nbody'),
      planRow(3, 'running', '# Still running'),
      planRow(4, 'cancelled', '## Summary\n\n# Newer plan'),
    ]));
    final st = c.state.value;
    expect(st.sessionPlans.map((p) => p.toolCallId), ['tc4', 'tc2']);
    expect(st.sessionPlans.map((p) => p.title), ['Newer plan', 'Older plan']);
    expect(st.sessionPlans.first.markdown, '## Summary\n\n# Newer plan');
    // The capsule keeps naming the newest plan.
    expect(st.sessionPlanTitle, 'Newer plan');
    c.dispose();
  });

  test('no settled plan: no rows and no capsule title', () {
    final c = controller();
    c.update(stateWith([
      {'rowId': 1, 'kind': 'turnHeader', 'turnId': 't1'},
      planRow(2, 'running', '# Not yet'),
    ]));
    expect(c.state.value.sessionPlans, isEmpty);
    expect(c.state.value.sessionPlanTitle, isNull);
    c.dispose();
  });

  test('a plan whose markdown has no heading keeps a null title', () {
    final c = controller();
    c.update(stateWith([
      {'rowId': 1, 'kind': 'turnHeader', 'turnId': 't1'},
      planRow(2, 'success', '   '),
    ]));
    // Whitespace-only markdown is not a plan at all: the section stays hidden
    // rather than listing an empty row.
    expect(c.state.value.sessionPlans, isEmpty);
    c.dispose();
  });
}
