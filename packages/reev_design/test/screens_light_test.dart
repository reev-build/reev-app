import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

/// Light-theme (zaiLight) goldens for the new screen kits: visual backup for
/// screens_contrast_test.dart, which audits the same color pairs numerically.
Widget _host(Widget child, Size size) {
  return MediaQuery(
    data: MediaQueryData(size: size, disableAnimations: true),
    child: MaterialApp(
      theme: ReevTheme.zaiLight(),
      home: Scaffold(body: SafeArea(child: child)),
    ),
  );
}

const _automations = [
  ReevAutomation(
    id: 'a1',
    name: 'Nightly test sweep',
    subtitle: 'Every day at 03:00 - in 11 hours',
    enabled: true,
    lastStatus: ReevRunStatus.success,
  ),
  ReevAutomation(
    id: 'a2',
    name: 'Weekly dependency audit',
    subtitle: 'Mondays at 09:00 - in 4 days',
    enabled: false,
    lastStatus: ReevRunStatus.failed,
  ),
];

const _notifications = [
  ReevNotification(
    id: 'n1',
    title: 'Approval needed',
    body: 'The agent wants to run flutter test.',
    timeLabel: '2m ago',
    kind: ReevNotificationKind.approval,
  ),
  ReevNotification(
    id: 'n2',
    title: 'Build finished',
    body: 'APK assembled in 3m 12s.',
    timeLabel: '1h ago',
    kind: ReevNotificationKind.info,
    read: true,
  ),
];

const _models = [
  ReevModelOption(
    id: 'k3',
    name: 'Kimi K3',
    detail: 'reasoning',
    state: ReevModelState.current,
  ),
  ReevModelOption(id: 'd4', name: 'DeepSeek V4', detail: 'fast'),
  ReevModelOption(
    id: 'g5',
    name: 'GLM 5 Ultra',
    detail: 'long context',
    state: ReevModelState.restricted,
    reasonLabel: 'Plan',
  ),
];

void main() {
  Future<void> scene(WidgetTester t, Widget w, String name) async {
    const size = Size(390, 844);
    t.view.physicalSize = size;
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(_host(w, size));
    await t.pump(const Duration(milliseconds: 400));
    await expectLater(
      find.byType(Scaffold),
      matchesGoldenFile('goldens/$name.png'),
    );
  }

  testWidgets('light automations', (t) async {
    await scene(
      t,
      const ReevAutomationsView(
        state: ReevViewState.content,
        automations: _automations,
        runs: [],
        emptyTitle: 'No automations yet',
        errorTitle: 'Could not load automations',
        retryLabel: 'Retry',
        historyLabel: 'Run history',
        offlineLabel: 'Offline - showing cached data',
        editLabel: 'Edit',
        runLabels: (
          success: 'Success',
          failed: 'Failed',
          running: 'Running',
          skipped: 'Skipped',
        ),
      ),
      'screen_light_automations',
    );
  });

  testWidgets('light notifications', (t) async {
    await scene(
      t,
      const ReevNotificationsView(
        state: ReevViewState.content,
        notifications: _notifications,
        permissions: [],
        offlineLabel: 'Offline - showing cached data',
        emptyTitle: 'No notifications',
        errorTitle: 'Could not load notifications',
        retryLabel: 'Retry',
        permissionsLabel: 'Permissions',
        systemLabel: 'System',
      ),
      'screen_light_notifications',
    );
  });

  testWidgets('light quota and model picker', (t) async {
    await scene(
      t,
      const Column(
        children: [
          ReevQuotaBanner(
            level: ReevQuotaLevel.warn,
            label: 'Approaching quota - 12% left',
            actionLabel: 'Manage',
          ),
          ReevModelPickerList(models: _models),
        ],
      ),
      'screen_light_quota',
    );
  });
}
