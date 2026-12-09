import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/sidebar/sidebar.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';

/// Rows 135 and 122: the recently-updated list is sectioned - pinned sessions
/// under their own label, then the rest by the period of their last activity.
///
/// The failure this guards against is not "no section". It is a section that
/// renders with the right shape and the wrong items: a pinned row that also
/// shows up in Today, a bucket that holds a row from another period, or a label
/// that is not the one the list passes in. So the widget case checks which row
/// sits under which header, by position, and the pure cases check membership.

// The same accessor the call site uses: `context.r` is ReevL10n.of(context).
final l = lookupReevL10n(const Locale('en'));

Widget _wrap(Widget child) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      locale: const Locale('en'),
      supportedLocales: AppL10n.supportedLocales,
      localizationsDelegates: AppL10n.delegates,
      debugShowCheckedModeBanner: false,
      home: Scaffold(body: child),
    );

ReevSidebar _sidebar(List<SidebarTask> tasks, {DateTime? now}) => ReevSidebar(
      tasks: tasks,
      projects: const [],
      now: now,
      onNewTask: () {},
      onAutomations: () {},
      onMarketplace: () {},
      onOpenTask: (_) {},
      onSettings: () {},
      onTaskAction: (_) {},
    );

SidebarSectionLabels _labels() => SidebarSectionLabels(
      pinned: l.taskListPinnedSection,
      periods: {
        SidebarPeriod.today: l.taskTimelineToday,
        SidebarPeriod.yesterday: l.taskTimelineYesterday,
        SidebarPeriod.thisWeek: l.taskTimelineThisWeek,
        SidebarPeriod.lastWeek: l.taskTimelineLastWeek,
        SidebarPeriod.thisMonth: l.taskTimelineThisMonth,
        SidebarPeriod.lastMonth: l.taskTimelineLastMonth,
        SidebarPeriod.older: l.taskTimelineOlder,
      },
    );

int _ms(DateTime t) => t.millisecondsSinceEpoch;

SidebarTask _task(String id, {bool pinned = false, DateTime? at}) => SidebarTask(
      id: id,
      title: id,
      pinned: pinned,
      updatedAtMs: at == null ? null : _ms(at),
    );

void main() {
  // A Wednesday, so the Monday-first week boundary is a fact and not the day
  // the suite happened to run.
  final now = DateTime(2026, 12, 9, 10);

  test('the fixture day is a Wednesday', () {
    expect(now.weekday, DateTime.wednesday);
  });

  group('periods', () {
    test('today, yesterday and the week boundaries', () {
      expect(sidebarPeriodOf(_ms(now.subtract(const Duration(hours: 1))), now),
          SidebarPeriod.today);
      // A timestamp after `now` is still today: a clock that disagrees with the
      // index is not a reason to hide the row.
      expect(sidebarPeriodOf(_ms(now.add(const Duration(hours: 3))), now),
          SidebarPeriod.today);
      expect(
          sidebarPeriodOf(_ms(DateTime(2026, 12, 8, 23)), now),
          SidebarPeriod.yesterday);
      // Monday of this week.
      expect(sidebarPeriodOf(_ms(DateTime(2026, 12, 7, 9)), now),
          SidebarPeriod.thisWeek);
      // Sunday before it.
      expect(sidebarPeriodOf(_ms(DateTime(2026, 12, 6, 9)), now),
          SidebarPeriod.lastWeek);
    });

    test('the month buckets need a month with room before its first week', () {
      final late = DateTime(2026, 12, 20, 10);
      expect(sidebarPeriodOf(_ms(DateTime(2026, 12, 2, 9)), late),
          SidebarPeriod.thisMonth);
      expect(sidebarPeriodOf(_ms(DateTime(2026, 11, 15, 9)), late),
          SidebarPeriod.lastMonth);
      expect(sidebarPeriodOf(_ms(DateTime(2026, 6, 1, 9)), late),
          SidebarPeriod.older);
    });
  });

  group('sections', () {
    test('a pinned session is in the pinned section and nowhere else', () {
      final sections = sidebarSections([
        _task('p1', pinned: true, at: now.subtract(const Duration(hours: 1))),
        _task('t1', at: now.subtract(const Duration(hours: 2))),
      ], now, _labels());

      expect(sections.map((s) => s.label), [
        l.taskListPinnedSection,
        l.taskTimelineToday,
      ]);
      expect(sections.first.tasks.map((t) => t.id), ['p1']);
      expect(sections.last.tasks.map((t) => t.id), ['t1'],
          reason: 'the pinned row is not repeated in its period');
    });

    test('the buckets come in the reference order, not in arrival order', () {
      final sections = sidebarSections([
        _task('old', at: DateTime(2026, 6, 1, 9)),
        _task('today', at: now.subtract(const Duration(hours: 1))),
        _task('yesterday', at: DateTime(2026, 12, 8, 23)),
      ], now, _labels());

      expect(sections.map((s) => s.label), [
        l.taskTimelineToday,
        l.taskTimelineYesterday,
        l.taskTimelineOlder,
      ]);
      expect(sections.map((s) => s.tasks.single.id),
          ['today', 'yesterday', 'old']);
    });

    test('a row with no timestamp is listed last with no period claimed', () {
      final sections = sidebarSections([
        _task('undated'),
        _task('today', at: now),
      ], now, _labels());

      expect(sections.map((s) => s.label), [l.taskTimelineToday, null]);
      expect(sections.last.tasks.single.id, 'undated');
    });

    test('nothing pinned means no pinned section', () {
      final sections = sidebarSections([_task('t', at: now)], now, _labels());
      expect(sections.map((s) => s.label), [l.taskTimelineToday]);
    });
  });

  testWidgets('each row is drawn under its own section header', (t) async {
    await t.pumpWidget(_wrap(_sidebar([
      _task('p1', pinned: true, at: now.subtract(const Duration(hours: 1))),
      _task('t1', at: now.subtract(const Duration(hours: 2))),
      _task('y1', at: DateTime(2026, 12, 8, 23)),
    ], now: now)));
    await t.pump(const Duration(milliseconds: 100));
    expect(t.takeException(), isNull);

    // The labels are the catalog's, drawn the way the list draws its own title.
    expect(find.text(l.taskListPinnedSection.toUpperCase()), findsOneWidget);
    expect(find.text(l.taskTimelineToday.toUpperCase()), findsOneWidget);
    expect(find.text(l.taskTimelineYesterday.toUpperCase()), findsOneWidget);

    double y(Key k) => t.getTopLeft(find.byKey(k)).dy;
    final pinnedHeader = y(ValueKey('sb.section.${l.taskListPinnedSection}'));
    final todayHeader = y(ValueKey('sb.section.${l.taskTimelineToday}'));
    final yesterdayHeader = y(ValueKey('sb.section.${l.taskTimelineYesterday}'));
    final p1 = y(const ValueKey('sb.task.p1'));
    final t1 = y(const ValueKey('sb.task.t1'));
    final y1 = y(const ValueKey('sb.task.y1'));

    // p1 sits between the pinned header and the Today header: in the pinned
    // section, and not in Today.
    expect(p1, greaterThan(pinnedHeader));
    expect(p1, lessThan(todayHeader));
    expect(t1, greaterThan(todayHeader));
    expect(t1, lessThan(yesterdayHeader));
    expect(y1, greaterThan(yesterdayHeader));
    // And it is drawn once, not once per section it could belong to.
    expect(find.byKey(const ValueKey('sb.task.p1')), findsOneWidget);
  });
}
