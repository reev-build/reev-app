import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

Widget _host(
  Widget child, {
  TextDirection dir = TextDirection.ltr,
  double textScale = 1.0,
  Size size = const Size(390, 844),
}) {
  return MediaQuery(
    data: MediaQueryData(
      size: size,
      disableAnimations: true,
      textScaler: TextScaler.linear(textScale),
    ),
    child: MaterialApp(
      theme: ReevTheme.zaiDark(),
      home: Directionality(
        textDirection: dir,
        child: Scaffold(body: SafeArea(child: child)),
      ),
    ),
  );
}

void _view(WidgetTester t, Size s) {
  t.view.physicalSize = s;
  t.view.devicePixelRatio = 1;
  addTearDown(t.view.reset);
}

const hooks = [
  ReevHook(id: 'h1', event: 'PreToolUse', command: './tool/check_rtl.sh'),
  ReevHook(
    id: 'h2',
    event: 'PostToolUse',
    command: 'dart run tool/check_tokens.dart lib',
    enabled: false,
  ),
];
const hooksAr = [
  ReevHook(id: 'h1', event: 'قبل تشغيل الأداة', command: './tool/check_rtl.sh'),
];
const skills = [
  ReevSkill(
    id: 's1',
    name: 'restaurant-booking',
    description: 'Reserves tables on OpenTable and Resy.',
    source: 'bundled',
  ),
  ReevSkill(
    id: 's2',
    name: 'weekly-report',
    description: 'Custom weekly summary skill written by the user.',
    source: 'user',
    enabled: false,
  ),
];
const mcpLabels = (
  connected: 'Connected',
  connecting: 'Connecting',
  failed: 'Failed',
  disconnected: 'Disconnected',
);
const mcpLabelsAr = (
  connected: 'متصل',
  connecting: 'جارٍ الاتصال',
  failed: 'فشل',
  disconnected: 'غير متصل',
);
const servers = [
  ReevMcpServer(
    id: 'm1',
    name: 'filesystem',
    url: 'mcp://localhost:8811/fs',
    status: ReevMcpStatus.connected,
    toolsCount: 12,
    toolsCountLabel: '12 tools',
  ),
  ReevMcpServer(
    id: 'm2',
    name: 'web search',
    url: 'mcp://search.internal:9000',
    status: ReevMcpStatus.failed,
  ),
  ReevMcpServer(
    id: 'm3',
    name: 'linear',
    url: 'mcp://linear.app/mcp',
    status: ReevMcpStatus.disconnected,
  ),
];
// Same servers with localized count labels; names and URLs stay English
// (technical text pinned LTR inside the RTL row).
const serversAr = [
  ReevMcpServer(
    id: 'm1',
    name: 'filesystem',
    url: 'mcp://localhost:8811/fs',
    status: ReevMcpStatus.connected,
    toolsCount: 12,
    toolsCountLabel: '12 أداة',
  ),
  ReevMcpServer(
    id: 'm2',
    name: 'web search',
    url: 'mcp://search.internal:9000',
    status: ReevMcpStatus.failed,
  ),
  ReevMcpServer(
    id: 'm3',
    name: 'linear',
    url: 'mcp://linear.app/mcp',
    status: ReevMcpStatus.disconnected,
  ),
];
const notifications = [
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
  ReevNotification(
    id: 'n3',
    title: 'Automation failed',
    body: 'Nightly sweep exited 1.',
    timeLabel: '5h ago',
    kind: ReevNotificationKind.failure,
  ),
];
const notificationsAr = [
  ReevNotification(
    id: 'n1',
    title: 'مطلوب موافقة على تشغيل أمر',
    body: 'يريد الوكيل تشغيل اختبارات فلاتر على الجهاز.',
    timeLabel: 'قبل دقيقتين',
    kind: ReevNotificationKind.approval,
  ),
];
const permissions = [
  ReevPermission(
    id: 'p1',
    name: 'Files',
    description: 'Read and write the project directory.',
    granted: true,
  ),
  ReevPermission(
    id: 'p2',
    name: 'Notifications',
    description: 'Owned by Android settings.',
    granted: true,
    revokable: false,
  ),
  ReevPermission(
    id: 'p3',
    name: 'Network',
    description: 'Reach MCP servers and providers.',
  ),
];
const models = [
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
  group('integrations behavior', () {
    testWidgets('hook toggle and edit fire', (t) async {
      String? toggled, edited;
      await t.pumpWidget(
        _host(
          ReevManagerView(
            state: ReevViewState.content,
            offlineLabel: 'Offline - showing cached data',
            emptyTitle: 'Nothing here yet',
            errorTitle: 'Could not load',
            retryLabel: 'Retry',
            content: ReevHookList(
              hooks: hooks,
              editLabel: 'Edit',
              onToggle: (id) => toggled = id,
              onEdit: (id) => edited = id,
            ),
          ),
        ),
      );
      await t.tap(find.byType(ReevSwitch).first);
      expect(toggled, 'h1');
      await t.tap(find.byTooltip('Edit').first);
      expect(edited, 'h1');
    });

    testWidgets('skill toggle fires; source badge shows', (t) async {
      String? toggled;
      await t.pumpWidget(
        _host(
          ReevManagerView(
            state: ReevViewState.content,
            offlineLabel: 'Offline - showing cached data',
            emptyTitle: 'Nothing here yet',
            errorTitle: 'Could not load',
            retryLabel: 'Retry',
            content: ReevSkillList(
              skills: skills,
              onToggle: (id) => toggled = id,
            ),
          ),
        ),
      );
      await t.tap(find.byType(ReevSwitch).first);
      expect(toggled, 's1');
      expect(find.text('bundled'), findsOneWidget);
    });

    testWidgets('mcp connect and disconnect fire; tools count shows', (
      t,
    ) async {
      String? connected, disconnected;
      await t.pumpWidget(
        _host(
          ReevManagerView(
            state: ReevViewState.content,
            offlineLabel: 'Offline - showing cached data',
            emptyTitle: 'Nothing here yet',
            errorTitle: 'Could not load',
            retryLabel: 'Retry',
            content: ReevMcpServerList(
              servers: servers,
              statusLabels: mcpLabels,
              connectLabel: 'Connect',
              disconnectTooltip: 'Disconnect',
              onConnect: (id) => connected = id,
              onDisconnect: (id) => disconnected = id,
            ),
          ),
        ),
      );
      expect(find.text('12 tools'), findsOneWidget);
      expect(find.byTooltip('Disconnect'), findsOneWidget);
      expect(find.byTooltip('Connect'), findsNWidgets(2));
      await t.tap(find.byTooltip('Disconnect'));
      expect(disconnected, 'm1');
      await t.tap(find.byTooltip('Connect').first);
      expect(connected, 'm2');
    });
  });

  group('notifications behavior', () {
    testWidgets('open fires; unread dot present', (t) async {
      String? opened;
      await t.pumpWidget(
        _host(
          ReevNotificationsView(
            state: ReevViewState.content,
            notifications: notifications,
            permissions: permissions,
            offlineLabel: 'Offline - showing cached data',
            emptyTitle: 'No notifications',
            errorTitle: 'Could not load notifications',
            retryLabel: 'Retry',
            permissionsLabel: 'Permissions',
            systemLabel: 'System',
            onOpen: (id) => opened = id,
          ),
        ),
      );
      await t.tap(find.text('Approval needed'));
      expect(opened, 'n1');
      expect(find.text('Permissions'), findsOneWidget);
    });

    testWidgets('system permission switch is disabled', (t) async {
      String? toggled;
      await t.pumpWidget(
        _host(
          ReevPermissionList(
            permissions: permissions,
            systemLabel: 'System',
            onToggle: (id) => toggled = id,
          ),
        ),
      );
      final switches = t
          .widgetList<ReevSwitch>(find.byType(ReevSwitch))
          .toList();
      expect(switches[1].onChanged, isNull);
      await t.tap(find.byType(ReevSwitch).at(1));
      expect(toggled, isNull);
      await t.tap(find.byType(ReevSwitch).first);
      expect(toggled, 'p1');
      expect(find.text('System'), findsOneWidget);
    });
  });

  group('quota behavior', () {
    testWidgets('banner levels render, action fires', (t) async {
      var acted = 0;
      for (final level in ReevQuotaLevel.values) {
        await t.pumpWidget(
          _host(
            ReevQuotaBanner(
              level: level,
              label: 'quota label $level',
              actionLabel: 'Manage',
              onAction: () => acted++,
            ),
          ),
        );
        expect(find.textContaining('quota label'), findsOneWidget);
      }
      await t.tap(find.text('Manage'));
      expect(acted, 1);
    });

    testWidgets('model picker: restricted disabled, current checked', (
      t,
    ) async {
      String? selected;
      await t.pumpWidget(
        _host(
          ReevModelPickerList(models: models, onSelect: (id) => selected = id),
        ),
      );
      await t.tap(find.text('GLM 5 Ultra'));
      expect(selected, isNull);
      await t.tap(find.text('DeepSeek V4'));
      expect(selected, 'd4');
      expect(find.byIcon(Icons.check_rounded), findsOneWidget);
      expect(find.text('Plan'), findsOneWidget);
    });
  });

  group('goldens', () {
    Future<void> scene(
      WidgetTester t,
      Widget w,
      String name, {
      TextDirection dir = TextDirection.ltr,
      double scale = 1.0,
    }) async {
      for (final (size, suffix) in [
        (const Size(390, 844), ''),
        (const Size(430, 932), '_lg'),
      ]) {
        _view(t, size);
        await t.pumpWidget(_host(w, dir: dir, textScale: scale, size: size));
        await t.pump(const Duration(milliseconds: 400));
        await expectLater(
          find.byType(Scaffold),
          matchesGoldenFile('goldens/$name$suffix.png'),
        );
      }
    }

    testWidgets('managers', (t) async {
      await scene(
        t,
        const ReevManagerView(
          state: ReevViewState.content,
          offlineLabel: 'Offline - showing cached data',
          emptyTitle: 'Nothing here yet',
          errorTitle: 'Could not load',
          retryLabel: 'Retry',
          content: ReevMcpServerList(
            servers: servers,
            statusLabels: mcpLabels,
            connectLabel: 'Connect',
            disconnectTooltip: 'Disconnect',
          ),
        ),
        'screen_mcp_ltr',
      );
      await scene(
        t,
        const ReevManagerView(
          state: ReevViewState.content,
          offlineLabel: 'غير متصل - تظهر بيانات مخزنة',
          emptyTitle: 'لا يوجد شيء هنا بعد',
          errorTitle: 'تعذر التحميل',
          retryLabel: 'إعادة المحاولة',
          content: ReevHookList(hooks: hooksAr, editLabel: 'تحرير'),
        ),
        'screen_hooks_rtl_ar',
        dir: TextDirection.rtl,
      );
      await scene(
        t,
        const ReevManagerView(
          state: ReevViewState.content,
          offlineLabel: 'Offline - showing cached data',
          emptyTitle: 'Nothing here yet',
          errorTitle: 'Could not load',
          retryLabel: 'Retry',
          content: ReevSkillList(skills: skills),
        ),
        'screen_skills_ltr',
      );
      await scene(
        t,
        const ReevManagerView(
          state: ReevViewState.empty,
          offlineLabel: 'Offline - showing cached data',
          emptyTitle: 'Nothing here yet',
          errorTitle: 'Could not load',
          retryLabel: 'Retry',
          content: SizedBox(),
        ),
        'screen_manager_empty',
      );
      await scene(
        t,
        const ReevManagerView(
          state: ReevViewState.loading,
          offlineLabel: 'Offline - showing cached data',
          emptyTitle: 'Nothing here yet',
          errorTitle: 'Could not load',
          retryLabel: 'Retry',
          content: SizedBox(),
        ),
        'screen_manager_loading',
      );
      await scene(
        t,
        ReevManagerView(
          state: ReevViewState.error,
          offlineLabel: 'Offline - showing cached data',
          emptyTitle: 'Nothing here yet',
          errorTitle: 'Could not load',
          retryLabel: 'Retry',
          onRetry: () {},
          content: SizedBox(),
        ),
        'screen_manager_error',
      );
      await scene(
        t,
        const ReevManagerView(
          state: ReevViewState.content,
          offline: true,
          offlineLabel: 'Offline - showing cached data',
          emptyTitle: 'Nothing here yet',
          errorTitle: 'Could not load',
          retryLabel: 'Retry',
          content: ReevMcpServerList(
            servers: servers,
            statusLabels: mcpLabels,
            connectLabel: 'Connect',
            disconnectTooltip: 'Disconnect',
          ),
        ),
        'screen_mcp_offline',
      );
      await scene(
        t,
        const ReevManagerView(
          state: ReevViewState.content,
          offlineLabel: 'غير متصل - تظهر بيانات مخزنة',
          emptyTitle: 'لا يوجد شيء هنا بعد',
          errorTitle: 'تعذر التحميل',
          retryLabel: 'إعادة المحاولة',
          content: ReevMcpServerList(
            servers: serversAr,
            statusLabels: mcpLabelsAr,
            connectLabel: 'اتصال',
            disconnectTooltip: 'قطع الاتصال',
          ),
        ),
        'screen_mcp_rtl_ar',
        dir: TextDirection.rtl,
      );
      await scene(
        t,
        const ReevManagerView(
          state: ReevViewState.content,
          offline: true,
          offlineLabel: 'غير متصل - تظهر بيانات مخزنة',
          emptyTitle: 'لا يوجد شيء هنا بعد',
          errorTitle: 'تعذر التحميل',
          retryLabel: 'إعادة المحاولة',
          content: ReevMcpServerList(
            servers: serversAr,
            statusLabels: mcpLabelsAr,
            connectLabel: 'اتصال',
            disconnectTooltip: 'قطع الاتصال',
          ),
        ),
        'screen_mcp_offline_rtl_ar',
        dir: TextDirection.rtl,
      );
    });

    testWidgets('notifications', (t) async {
      await scene(
        t,
        const ReevNotificationsView(
          state: ReevViewState.content,
          notifications: notifications,
          permissions: permissions,
          offlineLabel: 'Offline - showing cached data',
          emptyTitle: 'No notifications',
          errorTitle: 'Could not load notifications',
          retryLabel: 'Retry',
          permissionsLabel: 'Permissions',
          systemLabel: 'System',
        ),
        'screen_notifications_ltr',
      );
      await scene(
        t,
        const ReevNotificationsView(
          state: ReevViewState.content,
          offline: true,
          notifications: notificationsAr,
          permissions: permissions,
          offlineLabel: 'غير متصل - تظهر بيانات مخزنة',
          emptyTitle: 'لا توجد إشعارات',
          errorTitle: 'تعذر تحميل الإشعارات',
          retryLabel: 'إعادة المحاولة',
          permissionsLabel: 'الأذونات',
          systemLabel: 'النظام',
        ),
        'screen_notifications_rtl_ar',
        dir: TextDirection.rtl,
      );
      await scene(
        t,
        const ReevNotificationsView(
          state: ReevViewState.content,
          notifications: notifications,
          permissions: permissions,
          offlineLabel: 'Offline - showing cached data',
          emptyTitle: 'No notifications',
          errorTitle: 'Could not load notifications',
          retryLabel: 'Retry',
          permissionsLabel: 'Permissions',
          systemLabel: 'System',
        ),
        'screen_notifications_2x',
        scale: 2.0,
      );
    });

    testWidgets('quota', (t) async {
      await scene(
        t,
        const Column(
          children: [
            ReevQuotaBanner(
              level: ReevQuotaLevel.warn,
              label: '75% of daily quota used',
            ),
            ReevQuotaBanner(
              level: ReevQuotaLevel.critical,
              label: '90% of daily quota used',
              actionLabel: 'Manage',
            ),
            ReevQuotaBanner(
              level: ReevQuotaLevel.exhausted,
              label: 'Daily quota exhausted',
              resetLabel: 'resets in 3h',
            ),
            Divider(),
            ReevModelPickerList(models: models),
          ],
        ),
        'screen_quota_ltr',
      );
      await scene(
        t,
        const ReevModelPickerList(models: models),
        'screen_models_rtl_ar',
        dir: TextDirection.rtl,
      );
    });
  });
}
