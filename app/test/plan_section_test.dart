// The status panel's Progress section needs the session plan, which the
// engine sends in the snapshot (`plan.items`) and nothing mapped before.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/screens/state_session_controller.dart';
import 'package:reev_session_pane/reev_session_pane.dart';
import 'package:reev_state/reev_state.dart';

StateSessionController controller() => StateSessionController(
      sessionId: 's1',
      loadOlderFn: () async {},
      stopFn: () async {},
    );

ConversationState withPlan(Object? plan) => ConversationState(
      status: ConversationStatus.live,
      snapshot: ConversationSnapshot(
        seq: 1,
        rows: const RowsWindow(window: [], totalCount: 0),
        rest: {'plan': plan},
      ),
    );

void main() {
  test('plan items become pane tasks in wire order', () {
    final c = controller();
    c.update(withPlan({
      'items': [
        {'id': 'a', 'content': 'Read the failing test', 'status': 'completed'},
        {'id': 'b', 'content': 'Fix the parser', 'status': 'inProgress'},
        {'id': 'c', 'content': 'Run the suite', 'status': 'pending'},
      ]
    }));
    final tasks = c.state.value.tasks;
    expect(tasks.map((t) => t.title),
        ['Read the failing test', 'Fix the parser', 'Run the suite']);
    expect(tasks.map((t) => t.status.name), ['done', 'inProgress', 'pending']);
    expect(tasks.map((t) => t.id), ['a', 'b', 'c']);
    c.dispose();
  });

  test('an empty or missing plan is not an error', () {
    final c = controller();
    c.update(withPlan({'items': []}));
    expect(c.state.value.tasks, isEmpty);
    c.update(withPlan(null));
    expect(c.state.value.tasks, isEmpty);
    c.update(ConversationState(
      status: ConversationStatus.live,
      snapshot: ConversationSnapshot(seq: 1),
    ));
    expect(c.state.value.tasks, isEmpty);
    c.dispose();
  });

  test('a step without text is skipped, not rendered blank', () {
    final c = controller();
    c.update(withPlan({
      'items': [
        {'id': 'a', 'content': '  ', 'status': 'pending'},
        {'id': 'b', 'content': 'Real step', 'status': 'pending'},
      ]
    }));
    expect(c.state.value.tasks.map((t) => t.title), ['Real step']);
    c.dispose();
  });
}
