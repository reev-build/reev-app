import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/notifications_center.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_state/reev_state.dart';

const ws = WorkspaceKey('/w');

void main() {
  test('aggregates pending interventions into notifications', () {
    final c = ProviderContainer();
    addTearDown(c.dispose);
    final n = c.read(pendingInterventionsProvider(ws).notifier);
    n.addPermission('t1', {'requestId': 'p1', 'toolName': 'Bash'});
    n.addElicitation('t2', {'requestId': 'e1', 'question': 'Which file?'});
    n.addHookReview({'reviewId': 'h1', 'hook': 'PreToolUse', 'taskId': 't1'});

    final items = c.read(notificationsCenterProvider(ws));
    expect(items.map((i) => i.notification.id), ['p1', 'e1', 'h1']);
    expect(items[0].taskId, 't1');
    expect(items[0].notification.title, 'Bash');
    expect(items[1].notification.title, 'Which file?');
    expect(
        items.every(
            (i) => i.notification.kind == ReevNotificationKind.approval),
        isTrue);
    expect(c.read(notificationsCountProvider(ws)), 3);

    // Resolved requests drop out.
    n.removePermission('t1', 'p1');
    expect(c.read(notificationsCenterProvider(ws)).map((i) => i.notification.id),
        ['e1', 'h1']);
    expect(c.read(notificationsCountProvider(ws)), 2);
  });

  test('dedupes re-pushed requests by id', () {
    final c = ProviderContainer();
    addTearDown(c.dispose);
    final n = c.read(pendingInterventionsProvider(ws).notifier);
    n.addPermission('t1', {'requestId': 'p1'});
    n.addPermission('t1', {'requestId': 'p1'});
    expect(c.read(notificationsCountProvider(ws)), 1);
  });
}
