import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

Widget _host(
  Widget child, {
  TextDirection dir = TextDirection.ltr,
  bool reduceMotion = true,
  double textScale = 1.0,
  Size size = const Size(390, 844),
}) {
  return MediaQuery(
    data: MediaQueryData(
      size: size,
      disableAnimations: reduceMotion,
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

const stats = [
  ReevUsageStat(label: 'Cost', value: r'$4.21', icon: Icons.payments_outlined),
  ReevUsageStat(label: 'Tokens', value: '1.2M', icon: Icons.token_outlined),
  ReevUsageStat(label: 'Cache hit', value: '87%', icon: Icons.bolt_outlined),
];
const statsAr = [
  ReevUsageStat(label: 'التكلفة الإجمالية لهذا الأسبوع', value: r'$4.21'),
  ReevUsageStat(label: 'عدد الرموز المستهلكة', value: '1.2M'),
  ReevUsageStat(label: 'نسبة إصابة ذاكرة التخزين المؤقت', value: '87%'),
];
const days = [
  ReevUsageDay(label: 'Mon', value: 0.4),
  ReevUsageDay(label: 'Tue', value: 0.9),
  ReevUsageDay(label: 'Wed', value: 0.2),
  ReevUsageDay(label: 'Thu', value: 1.4),
  ReevUsageDay(label: 'Fri', value: 0.7),
];
const metrics = [
  ReevUsageStat(label: 'Tokens in', value: '812,400'),
  ReevUsageStat(label: 'Tokens out', value: '98,120'),
  ReevUsageStat(label: 'Cache read', value: '2.1M'),
  ReevUsageStat(label: 'Wall time', value: '3h 42m'),
];

const turns = [
  ReevTurn(title: 'Fix login redirect', timeLabel: '14:02'),
  ReevTurn(
    title: 'Add usage dashboard',
    timeLabel: '14:31',
    status: ReevTurnStatus.current,
    selected: true,
  ),
  ReevTurn(
    title: 'Polish pass',
    timeLabel: 'upcoming',
    status: ReevTurnStatus.upcoming,
  ),
];
const turnsAr = [
  ReevTurn(title: 'إصلاح إعادة التوجيه بعد تسجيل الدخول', timeLabel: '14:02'),
  ReevTurn(
    title: 'إضافة لوحة معلومات الاستخدام مع مقاييس المسجل',
    timeLabel: '14:31',
    status: ReevTurnStatus.current,
    selected: true,
  ),
];
const files = [
  ReevRestoreFile(
    path: 'lib/main.dart',
    change: ReevRestoreChange.modified,
    linesLabel: '+12 -4',
  ),
  ReevRestoreFile(
    path: 'assets/icon.svg',
    change: ReevRestoreChange.added,
    linesLabel: '+96',
  ),
];

const subagents = [
  const ReevSubagent(
    id: 'a',
    name: 'design-system',
    detail: 'editing lib/src/widgets/reev_usage.dart',
    status: ReevSubagentStatus.running,
    children: [
      ReevSubagent(id: 'a1', name: 'tests', status: ReevSubagentStatus.done),
      ReevSubagent(
        id: 'a2',
        name: 'goldens',
        status: ReevSubagentStatus.queued,
      ),
    ],
  ),
  const ReevSubagent(
    id: 'b',
    name: 'session-pane',
    status: ReevSubagentStatus.queued,
  ),
];

const runLabels = (
  success: 'Success',
  failed: 'Failed',
  running: 'Running',
  skipped: 'Skipped',
);
const subagentLabels = (
  queued: 'Queued',
  running: 'Running',
  done: 'Done',
  failed: 'Failed',
  canceled: 'Canceled',
);
const changeLabels = (added: 'A', modified: 'M', deleted: 'D');

const automations = [
  ReevAutomation(
    id: 'nightly',
    name: 'Nightly test sweep',
    subtitle: 'Every day at 03:00 - in 11 hours',
    lastStatus: ReevRunStatus.success,
  ),
  ReevAutomation(
    id: 'weekly',
    name: 'Weekly dependency audit',
    subtitle: 'Mondays at 09:00 - in 4 days',
    enabled: false,
    lastStatus: ReevRunStatus.failed,
  ),
];
const automationsAr = [
  ReevAutomation(
    id: 'nightly',
    name: 'فحص الاختبارات الليلي لكل الحزم',
    subtitle: 'كل يوم في الساعة الثالثة فجرا - بعد 11 ساعة',
    lastStatus: ReevRunStatus.success,
  ),
];
const runs = [
  ReevAutomationRun(
    status: ReevRunStatus.success,
    timeLabel: 'Today 03:00',
    durationLabel: '4m 12s',
    summary: '534 tests passed',
  ),
  ReevAutomationRun(
    status: ReevRunStatus.failed,
    timeLabel: 'Yesterday 03:00',
    durationLabel: '1m 03s',
    summary: 'flutter analyze failed',
  ),
];

void main() {
  group('usage behavior', () {
    testWidgets('summary, chart and metrics render', (t) async {
      await t.pumpWidget(
        _host(
          const ReevUsageDashboard(
            state: ReevViewState.content,
            stats: stats,
            days: days,
            metrics: metrics,
            emptyTitle: 'No usage yet',
            errorTitle: 'Could not load usage',
            retryLabel: 'Retry',
            offlineLabel: 'Offline - showing cached data',
            sectionLabels: ('Daily', 'Recorder'),
          ),
        ),
      );
      expect(find.text(r'$4.21'), findsOneWidget);
      expect(find.text('Tokens in'), findsOneWidget);
      expect(find.byType(ReevUsageBarChart), findsOneWidget);
    });

    testWidgets('error state retries', (t) async {
      var retries = 0;
      await t.pumpWidget(
        _host(
          ReevUsageDashboard(
            state: ReevViewState.error,
            onRetry: () => retries++,
            emptyTitle: 'No usage yet',
            errorTitle: 'Could not load usage',
            retryLabel: 'Retry',
            offlineLabel: 'Offline - showing cached data',
            sectionLabels: ('Daily', 'Recorder'),
          ),
        ),
      );
      await t.tap(find.text('Retry'));
      expect(retries, 1);
    });
  });

  group('rewind behavior', () {
    testWidgets('turn select and file toggle fire', (t) async {
      int? turn, file;
      await t.pumpWidget(
        _host(
          ReevRewindView(
            state: ReevViewState.content,
            turns: turns,
            files: files,
            onSelectTurn: (i) => turn = i,
            onToggleFile: (i) => file = i,
            emptyTitle: 'Nothing to rewind',
            errorTitle: 'Could not load turns',
            retryLabel: 'Retry',
            offlineLabel: 'Offline - showing cached data',
            changeLabels: changeLabels,
            conflictTitle: 'Newer local changes',
            keepLabel: 'Keep both',
            overwriteLabel: 'Overwrite local',
          ),
        ),
      );
      await t.tap(find.text('Fix login redirect'));
      expect(turn, 0);
      await t.tap(find.byType(Checkbox).first);
      expect(file, 0);
    });

    testWidgets('conflict actions fire', (t) async {
      var kept = 0, overwrote = 0;
      await t.pumpWidget(
        _host(
          ReevRewindView(
            state: ReevViewState.content,
            conflicts: const ['lib/main.dart'],
            onKeep: () => kept++,
            onOverwrite: () => overwrote++,
            emptyTitle: 'Nothing to rewind',
            errorTitle: 'Could not load turns',
            retryLabel: 'Retry',
            offlineLabel: 'Offline - showing cached data',
            changeLabels: changeLabels,
            conflictTitle: 'Newer local changes',
            keepLabel: 'Keep both',
            overwriteLabel: 'Overwrite local',
          ),
        ),
      );
      await t.tap(find.text('Keep both'));
      await t.tap(find.text('Overwrite local'));
      expect(kept, 1);
      expect(overwrote, 1);
    });
  });

  group('subagents behavior', () {
    testWidgets('collapse hides children, cancel fires', (t) async {
      String? canceled;
      await t.pumpWidget(
        _host(
          ReevSubagentTreeView(
            state: ReevViewState.content,
            roots: subagents,
            onCancel: (id) => canceled = id,
            statusLabels: subagentLabels,
            cancelLabel: 'Cancel',
            emptyTitle: 'No subagents running',
            errorTitle: 'Could not load subagents',
            retryLabel: 'Retry',
            offlineLabel: 'Offline - showing cached data',
          ),
        ),
      );
      expect(find.text('tests'), findsOneWidget);
      await t.tap(find.byIcon(Icons.expand_more_rounded));
      await t.pump();
      expect(find.text('tests'), findsNothing);
      await t.tap(find.byTooltip('Cancel').first);
      expect(canceled, 'a');
    });
  });

  group('automations behavior', () {
    testWidgets('toggle and edit fire', (t) async {
      String? toggled, edited;
      await t.pumpWidget(
        _host(
          ReevAutomationsView(
            state: ReevViewState.content,
            automations: automations,
            runs: runs,
            onToggle: (id) => toggled = id,
            onEdit: (id) => edited = id,
            emptyTitle: 'No automations yet',
            errorTitle: 'Could not load automations',
            retryLabel: 'Retry',
            historyLabel: 'Run history',
            offlineLabel: 'Offline - showing cached data',
            editLabel: 'Edit',
            runLabels: runLabels,
          ),
        ),
      );
      await t.tap(find.byType(ReevSwitch).first);
      expect(toggled, 'nightly');
      await t.tap(find.byTooltip('Edit').first);
      expect(edited, 'nightly');
      expect(find.text('534 tests passed'), findsOneWidget);
    });
  });

  group('offline banner', () {
    testWidgets('shows above content', (t) async {
      await t.pumpWidget(
        _host(
          const ReevAutomationsView(
            state: ReevViewState.content,
            offline: true,
            automations: automations,
            emptyTitle: 'No automations yet',
            errorTitle: 'Could not load automations',
            retryLabel: 'Retry',
            historyLabel: 'Run history',
            offlineLabel: 'Offline - showing cached data',
            editLabel: 'Edit',
            runLabels: runLabels,
          ),
        ),
      );
      expect(find.text('Offline - showing cached data'), findsOneWidget);
      expect(find.text('Nightly test sweep'), findsOneWidget);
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

    testWidgets('usage', (t) async {
      await scene(
        t,
        const ReevUsageDashboard(
          state: ReevViewState.content,
          stats: stats,
          days: days,
          metrics: metrics,
          emptyTitle: 'No usage yet',
          errorTitle: 'Could not load usage',
          retryLabel: 'Retry',
          offlineLabel: 'Offline - showing cached data',
          sectionLabels: ('Daily', 'Recorder'),
        ),
        'screen_usage_ltr',
      );
      await scene(
        t,
        const ReevUsageDashboard(
          state: ReevViewState.content,
          stats: statsAr,
          days: days,
          metrics: metrics,
          emptyTitle: 'لا يوجد استخدام بعد',
          errorTitle: 'تعذر تحميل الاستخدام',
          retryLabel: 'إعادة المحاولة',
          offlineLabel: 'غير متصل - تظهر بيانات مخزنة',
          sectionLabels: ('اليومي', 'المسجل'),
        ),
        'screen_usage_rtl_ar',
        dir: TextDirection.rtl,
      );
      await scene(
        t,
        const ReevUsageDashboard(
          state: ReevViewState.content,
          offline: true,
          stats: stats,
          days: days,
          metrics: metrics,
          emptyTitle: 'No usage yet',
          errorTitle: 'Could not load usage',
          retryLabel: 'Retry',
          offlineLabel: 'Offline - showing cached data',
          sectionLabels: ('Daily', 'Recorder'),
        ),
        'screen_usage_2x',
        scale: 2.0,
      );
    });

    testWidgets('rewind', (t) async {
      await scene(
        t,
        const ReevRewindView(
          state: ReevViewState.content,
          turns: turns,
          files: files,
          conflicts: ['lib/main.dart'],
          emptyTitle: 'Nothing to rewind',
          errorTitle: 'Could not load turns',
          retryLabel: 'Retry',
          offlineLabel: 'Offline - showing cached data',
          changeLabels: changeLabels,
          conflictTitle: 'Newer local changes',
          keepLabel: 'Keep both',
          overwriteLabel: 'Overwrite local',
        ),
        'screen_rewind_ltr',
      );
      await scene(
        t,
        const ReevRewindView(
          state: ReevViewState.content,
          turns: turnsAr,
          files: files,
          emptyTitle: 'لا يوجد ما يمكن التراجع عنه',
          errorTitle: 'تعذر تحميل الجولات',
          retryLabel: 'إعادة المحاولة',
          offlineLabel: 'غير متصل - تظهر بيانات مخزنة',
          changeLabels: (added: 'ج', modified: 'م', deleted: 'ح'),
          conflictTitle: 'تغييرات محلية أحدث',
          keepLabel: 'الاحتفاظ بالاثنين',
          overwriteLabel: 'استبدال المحلي',
        ),
        'screen_rewind_rtl_ar',
        dir: TextDirection.rtl,
      );
      await scene(
        t,
        const ReevRewindView(
          state: ReevViewState.empty,
          emptyTitle: 'Nothing to rewind',
          errorTitle: 'Could not load turns',
          retryLabel: 'Retry',
          offlineLabel: 'Offline - showing cached data',
          changeLabels: changeLabels,
          conflictTitle: 'Newer local changes',
          keepLabel: 'Keep both',
          overwriteLabel: 'Overwrite local',
        ),
        'screen_rewind_empty',
      );
    });

    testWidgets('subagents', (t) async {
      await scene(
        t,
        const ReevSubagentTreeView(
          state: ReevViewState.content,
          roots: subagents,
          statusLabels: subagentLabels,
          cancelLabel: 'Cancel',
          emptyTitle: 'No subagents running',
          errorTitle: 'Could not load subagents',
          retryLabel: 'Retry',
          offlineLabel: 'Offline - showing cached data',
        ),
        'screen_subagents_ltr',
      );
      await scene(
        t,
        const ReevSubagentTreeView(
          state: ReevViewState.content,
          roots: subagents,
          statusLabels: (
            queued: 'في الانتظار',
            running: 'يعمل',
            done: 'تم',
            failed: 'فشل',
            canceled: 'ألغي',
          ),
          cancelLabel: 'إلغاء',
          emptyTitle: 'لا توجد وكلاء فرعيون',
          errorTitle: 'تعذر تحميل الوكلاء',
          retryLabel: 'إعادة المحاولة',
          offlineLabel: 'غير متصل - تظهر بيانات مخزنة',
        ),
        'screen_subagents_rtl_ar',
        dir: TextDirection.rtl,
      );
      await scene(
        t,
        const ReevSubagentTreeView(
          state: ReevViewState.error,
          statusLabels: subagentLabels,
          cancelLabel: 'Cancel',
          emptyTitle: 'No subagents running',
          errorTitle: 'Could not load subagents',
          retryLabel: 'Retry',
          offlineLabel: 'Offline - showing cached data',
        ),
        'screen_subagents_error',
      );
      // 2x with a long name: the name column must keep the full row width
      // (badge and cancel sit under the name), no ellipsis.
      await scene(
        t,
        const ReevSubagentTreeView(
          state: ReevViewState.content,
          roots: [
            ReevSubagent(
              id: 'a',
              name: 'design-system-golden-regeneration',
              detail: 'editing lib/src/widgets/reev_usage.dart',
              status: ReevSubagentStatus.running,
            ),
          ],
          statusLabels: subagentLabels,
          cancelLabel: 'Cancel',
          emptyTitle: 'No subagents running',
          errorTitle: 'Could not load subagents',
          retryLabel: 'Retry',
          offlineLabel: 'Offline - showing cached data',
        ),
        'screen_subagents_2x',
        scale: 2.0,
      );
    });

    testWidgets('automations', (t) async {
      await scene(
        t,
        const ReevAutomationsView(
          state: ReevViewState.content,
          automations: automations,
          runs: runs,
          emptyTitle: 'No automations yet',
          errorTitle: 'Could not load automations',
          retryLabel: 'Retry',
          historyLabel: 'Run history',
          offlineLabel: 'Offline - showing cached data',
          editLabel: 'Edit',
          runLabels: runLabels,
        ),
        'screen_automations_ltr',
      );
      await scene(
        t,
        const ReevAutomationsView(
          state: ReevViewState.content,
          automations: automationsAr,
          runs: runs,
          emptyTitle: 'لا توجد أتمتة بعد',
          errorTitle: 'تعذر تحميل الأتمتة',
          retryLabel: 'إعادة المحاولة',
          historyLabel: 'سجل التشغيل',
          offlineLabel: 'غير متصل - تظهر بيانات مخزنة',
          editLabel: 'تحرير',
          runLabels: (
            success: 'نجح',
            failed: 'فشل',
            running: 'يعمل',
            skipped: 'تخطي',
          ),
        ),
        'screen_automations_rtl_ar',
        dir: TextDirection.rtl,
      );
      await scene(
        t,
        const ReevAutomationsView(
          state: ReevViewState.content,
          offline: true,
          automations: automations,
          runs: runs,
          emptyTitle: 'No automations yet',
          errorTitle: 'Could not load automations',
          retryLabel: 'Retry',
          historyLabel: 'Run history',
          offlineLabel: 'Offline - showing cached data',
          editLabel: 'Edit',
          runLabels: runLabels,
        ),
        'screen_automations_2x',
        scale: 2.0,
      );
    });
  });
}
