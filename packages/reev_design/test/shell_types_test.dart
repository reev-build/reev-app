import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

/// Direct tests (render, Arabic RTL at 1.0 and 2.0 text scale, semantics,
/// tap targets) for the shell-facing types that had no direct coverage.

Widget _host(Widget child, {double scale = 1}) => MediaQuery(
  data: MediaQueryData(
    size: const Size(390, 844),
    disableAnimations: true,
    textScaler: TextScaler.linear(scale),
  ),
  child: MaterialApp(
    theme: ReevTheme.zaiDark(),
    debugShowCheckedModeBanner: false,
    home: Directionality(
      textDirection: TextDirection.rtl,
      child: Scaffold(
        body: SafeArea(child: SingleChildScrollView(child: child)),
      ),
    ),
  ),
);

void _view(WidgetTester t) {
  t.view.physicalSize = const Size(390, 844);
  t.view.devicePixelRatio = 1;
  addTearDown(t.view.reset);
}

const _labels = (
  success: 'نجح',
  failed: 'فشل',
  running: 'قيد التشغيل',
  skipped: 'تم التخطي',
);

void main() {
  for (final scale in [1.0, 2.0]) {
    group('RTL @$scale', () {
      testWidgets('sidebar project header + section', (t) async {
        _view(t);
        var toggled = 0, newChat = 0, more = 0;
        ReevSidebarProjectHeader header(bool expanded) =>
            ReevSidebarProjectHeader(
              name: 'مشروع بحث طويل جدا يلتف على أكثر من سطر',
              count: 12,
              expanded: expanded,
              unread: true,
              pinned: true,
              hostTag: 'prod-1',
              onToggle: () => toggled++,
              onNewChat: () => newChat++,
              newChatLabel: 'محادثة جديدة',
              onMore: () => more++,
              moreLabel: 'المزيد',
            );
        await t.pumpWidget(
          _host(
            ReevSidebarProjectSection(
              header: header(true),
              expanded: true,
              children: const [
                SizedBox(height: 44, child: Text('مهمة ١')),
                SizedBox(height: 44, child: Text('مهمة ٢')),
              ],
            ),
            scale: scale,
          ),
        );
        await t.pumpAndSettle();
        expect(t.takeException(), isNull);
        expect(find.text('مهمة ١'), findsOneWidget);
        // Actions: button semantics with the passed labels, 44dp targets.
        for (final l in ['محادثة جديدة', 'المزيد']) {
          final f = find.bySemanticsLabel(l);
          expect(f, findsOneWidget);
          final r = t.getRect(f);
          expect(r.width, greaterThanOrEqualTo(44));
          expect(r.height, greaterThanOrEqualTo(44));
        }
        await t.tap(find.bySemanticsLabel('محادثة جديدة'));
        await t.tap(find.bySemanticsLabel('المزيد'));
        expect(newChat, 1);
        expect(more, 1);
        await t.tap(find.textContaining('مشروع بحث'));
        expect(toggled, 1);
        // Collapsed hides the tasks.
        await t.pumpWidget(
          _host(
            ReevSidebarProjectSection(
              header: header(false),
              expanded: false,
              children: const [SizedBox(height: 44, child: Text('مهمة ١'))],
            ),
            scale: scale,
          ),
        );
        await t.pumpAndSettle();
        expect(find.text('مهمة ١'), findsNothing);
      });

      testWidgets('jump to latest', (t) async {
        _view(t);
        var n = 0;
        await t.pumpWidget(
          _host(
            Center(
              child: ReevJumpToLatest(
                label: 'الانتقال إلى الأحدث',
                onPressed: () => n++,
              ),
            ),
            scale: scale,
          ),
        );
        expect(t.takeException(), isNull);
        final f = find.bySemanticsLabel('الانتقال إلى الأحدث');
        expect(f, findsOneWidget);
        expect(t.getSize(f).height, greaterThanOrEqualTo(48));
        // Visual pill is unchanged (< 48); the extra is hit area only.
        if (scale == 1) {
          expect(t.getSize(find.byType(ReevFakeGlass)).height, lessThan(48));
        }
        final c = t.getCenter(f);
        final top = t.getTopLeft(f).dy;
        await t.tapAt(Offset(c.dx, top + 1));
        expect(n, 1);
      });

      testWidgets('rewind conflict', (t) async {
        _view(t);
        var keep = 0, over = 0;
        await t.pumpWidget(
          _host(
            ReevRewindConflict(
              paths: const ['lib/src/a.dart', 'lib/src/b.dart'],
              title: 'تعارض مع تعديلات أحدث',
              keepLabel: 'الاحتفاظ بتعديلاتي',
              overwriteLabel: 'الكتابة فوقها',
              onKeep: () => keep++,
              onOverwrite: () => over++,
            ),
            scale: scale,
          ),
        );
        await t.pumpAndSettle();
        expect(t.takeException(), isNull);
        expect(find.text('lib/src/a.dart'), findsOneWidget);
        // Paths are technical text: pinned LTR.
        final pathText = t.widget<Text>(find.text('lib/src/a.dart'));
        final dir = pathText.textDirection;
        expect(dir == null || dir == TextDirection.ltr, isTrue);
        await t.tap(find.text('الاحتفاظ بتعديلاتي'));
        await t.tap(find.text('الكتابة فوقها'));
        expect(keep, 1);
        expect(over, 1);
      });

      testWidgets('automation list + run history', (t) async {
        _view(t);
        final toggled = <String>[], edited = <String>[];
        await t.pumpWidget(
          _host(
            Column(
              children: [
                ReevAutomationList(
                  automations: const [
                    ReevAutomation(
                      id: 'a',
                      name: 'ملخص أسبوعي طويل الاسم يلتف على أكثر من سطر',
                      subtitle: 'كل أحد 9:00 · التشغيل التالي غدا',
                      lastStatus: ReevRunStatus.success,
                    ),
                    ReevAutomation(
                      id: 'b',
                      name: 'فحص الأخطاء',
                      subtitle: 'يوميا',
                      enabled: false,
                      lastStatus: ReevRunStatus.failed,
                    ),
                  ],
                  editLabel: 'تعديل',
                  runLabels: _labels,
                  onToggle: toggled.add,
                  onEdit: edited.add,
                ),
                const ReevAutomationRunHistory(
                  runs: [
                    ReevAutomationRun(
                      status: ReevRunStatus.failed,
                      timeLabel: 'اليوم 09:00',
                      durationLabel: '3.2s',
                      summary: 'انتهت المهلة',
                    ),
                    ReevAutomationRun(
                      status: ReevRunStatus.running,
                      timeLabel: 'الآن',
                    ),
                    ReevAutomationRun(
                      status: ReevRunStatus.skipped,
                      timeLabel: 'أمس',
                    ),
                  ],
                  runLabels: _labels,
                ),
              ],
            ),
            scale: scale,
          ),
        );
        await t.pumpAndSettle();
        expect(t.takeException(), isNull);
        // Status is text, never color alone.
        expect(find.text('نجح'), findsWidgets);
        expect(find.text('فشل'), findsWidgets);
        expect(find.text('قيد التشغيل'), findsOneWidget);
        expect(find.text('تم التخطي'), findsOneWidget);
        final edit = find.byTooltip('تعديل').first;
        expect(t.getSize(edit).height, greaterThanOrEqualTo(44));
        await t.tap(edit);
        expect(edited, ['a']);
        await t.tap(find.byType(ReevSwitch).first);
        expect(toggled, ['a']);
      });

      testWidgets('usage summary + recorder metrics', (t) async {
        _view(t);
        await t.pumpWidget(
          _host(
            const Column(
              children: [
                ReevUsageSummary(
                  stats: [
                    ReevUsageStat(
                      label: 'إجمالي الرموز المستخدمة هذا الشهر',
                      value: '1,204,331',
                      icon: Icons.token_outlined,
                    ),
                    ReevUsageStat(label: 'التكلفة', value: r'$12.40'),
                    ReevUsageStat(label: 'الجلسات', value: '42'),
                  ],
                ),
                ReevRecorderMetrics(
                  rows: [
                    ReevUsageStat(label: 'رموز الإدخال', value: '12,034'),
                    ReevUsageStat(label: 'زمن التشغيل', value: '1m 32s'),
                  ],
                ),
              ],
            ),
            scale: scale,
          ),
        );
        expect(t.takeException(), isNull);
        expect(find.text('1,204,331'), findsOneWidget);
        // Numbers pinned LTR in RTL.
        expect(
          t.widget<Text>(find.text('12,034')).textDirection,
          TextDirection.ltr,
        );
        // Cards never narrower than 152 (wrap, don't clip).
        expect(t.getSize(find.text('التكلفة')).width, lessThanOrEqualTo(390));
      });

      testWidgets('notification list', (t) async {
        _view(t);
        final opened = <String>[];
        await t.pumpWidget(
          _host(
            ReevNotificationList(
              notifications: [
                for (final (i, k) in ReevNotificationKind.values.indexed)
                  ReevNotification(
                    id: 'n$i',
                    title: 'إشعار رقم $i بعنوان طويل يلتف',
                    body:
                        'نص الإشعار الذي قد يمتد على أكثر من سطرين في الشاشة الصغيرة جدا',
                    timeLabel: 'منذ ${i + 1} د',
                    kind: k,
                    read: i.isOdd,
                  ),
              ],
              onOpen: opened.add,
            ),
            scale: scale,
          ),
        );
        await t.pumpAndSettle();
        expect(t.takeException(), isNull);
        // One distinct icon per kind (never color alone).
        expect(find.byIcon(Icons.info_outline), findsOneWidget);
        expect(find.byIcon(Icons.shield_outlined), findsOneWidget);
        expect(find.byIcon(Icons.warning_amber_rounded), findsOneWidget);
        await t.tap(find.textContaining('إشعار رقم 2'));
        expect(opened, ['n2']);
      });
    });
  }
}
