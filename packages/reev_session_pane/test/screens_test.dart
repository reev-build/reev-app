import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

const _sizes = [Size(390, 844), Size(412, 915), Size(430, 932)];
final _now = DateTime(2026, 12, 2, 10, 30);

/// The clock the one-shot fixtures render against, and the instant they schedule.
///
/// Both are RELATIVE on purpose. The stored shape renders as "Once Tomorrow 09:00", which is a
/// calendar-day comparison against the rendering clock, so a fixed date turns that line into
/// "Today" the moment the date arrives and the golden can never match again. It did exactly that:
/// the fixture was pinned to DateTime(2026, 12, 7, 9), gate run 47718259772 started 23:47Z on Dec 6
/// and matched the master, and run 47721363491 started 00:17Z on Dec 7 and rendered "Today 09:00".
final _shotBase = DateTime.now();
final _shotNow = DateTime(_shotBase.year, _shotBase.month, _shotBase.day, 10, 30);
DateTime get _shotAt => DateTime(_shotBase.year, _shotBase.month, _shotBase.day + 1, 9);

double _scale = 1.0;

Widget _app(Widget home, {bool ar = false, Brightness b = Brightness.light}) =>
    MaterialApp(
      builder: (c, child) => MediaQuery(
          data:
              MediaQuery.of(c).copyWith(textScaler: TextScaler.linear(_scale)),
          child: child!),
      debugShowCheckedModeBanner: false,
      locale: Locale(ar ? 'ar' : 'en'),
      theme: b == Brightness.dark ? ReevTheme.zaiDark() : ReevTheme.zaiLight(),
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      home: home,
    );

Future<void> _size(WidgetTester t, Size s) async {
  t.view.physicalSize = Size(s.width * 2.75, s.height * 2.75);
  t.view.devicePixelRatio = 2.75;
  addTearDown(t.view.reset);
}

Future<void> _golden(WidgetTester t, String name, Size s) async {
  await expectLater(
      find.byKey(const Key('shot')),
      matchesGoldenFile(
          'goldens/screens/${name}_${s.width.toInt()}x${s.height.toInt()}.png'));
}

Widget _shot(Widget app) => RepaintBoundary(key: const Key('shot'), child: app);

void main() {
  // ---- goldens: 3 phone sizes x en/ar ----
  for (final sc in [1.0, 2.0]) {
    group('scale $sc', () {
      setUp(() => _scale = sc);
      tearDown(() => _scale = 1.0);
      for (final sz in _sizes) {
        for (final ar in [false, true]) {
          final tag = (ar ? 'ar' : 'en') + (sc == 1.0 ? '' : '_2x');
          testWidgets('rewind screen $tag ${sz.width.toInt()}', (t) async {
            await _size(t, sz);
            await t.pumpWidget(_shot(_app(
                RewindScreen(source: MockRewindSource(ar: ar), now: _now),
                ar: ar)));
            await t.pump(const Duration(milliseconds: 400));
            await t.pump(const Duration(milliseconds: 600));
            await _golden(t, 'rewind_$tag', sz);
          });
          testWidgets('rewind sheet $tag ${sz.width.toInt()}', (t) async {
            await _size(t, sz);
            await t.pumpWidget(_shot(_app(
                Scaffold(
                    body: RewindSheet(
                        source: MockRewindSource(ar: ar),
                        turn: RewindTurnInfo(
                            id: 't2',
                            title: ar
                                ? 'إضافة تخزين رمز التحديث مع اختبار انحدار يغطي حالة انتهاء الصلاحية بالكامل'
                                : 'Add refresh token storage and a regression test that covers the expired case',
                            time: _now))),
                ar: ar)));
            await t.pump(const Duration(milliseconds: 400));
            await t.pump(const Duration(milliseconds: 600));
            await _golden(t, 'rewind_sheet_$tag', sz);
          });
          testWidgets('usage screen $tag ${sz.width.toInt()}', (t) async {
            await _size(t, sz);
            await t.pumpWidget(_shot(
                _app(UsageScreen(source: MockUsageSource(ar: ar)), ar: ar)));
            await t.pump(const Duration(milliseconds: 800));
            await t.pump(const Duration(milliseconds: 600));
            await _golden(t, 'usage_$tag', sz);
          });
          testWidgets('subagents screen $tag ${sz.width.toInt()}', (t) async {
            await _size(t, sz);
            await t.pumpWidget(_shot(_app(
                SubagentsScreen(
                    source: MockSubagentSource(
                        initial: ar
                            ? MockSubagentSource.sampleAr()
                            : MockSubagentSource.sample())),
                ar: ar)));
            await t.pump(const Duration(milliseconds: 400));
            await t.pump(const Duration(milliseconds: 600));
            await _golden(t, 'subagents_$tag', sz);
          });
          testWidgets('automations screen $tag ${sz.width.toInt()}', (t) async {
            await _size(t, sz);
            await t.pumpWidget(_shot(_app(
                AutomationsScreen(
                    source: MockAutomationsSource(now: _now, ar: ar),
                    now: _now),
                ar: ar)));
            await t.pump(const Duration(milliseconds: 400));
            await t.pump(const Duration(milliseconds: 600));
            await _golden(t, 'automations_$tag', sz);
          });
          testWidgets('automations inbox $tag ${sz.width.toInt()}', (t) async {
            await _size(t, sz);
            await t.pumpWidget(_shot(_app(
                AutomationsScreen(
                    source: MockAutomationsSource(now: _now, ar: ar),
                    now: _now),
                ar: ar)));
            await t.pump(const Duration(milliseconds: 400));
            await t.tap(find.byKey(const Key('tab-inbox')));
            await t.pump(const Duration(milliseconds: 400));
            await t.pump(const Duration(milliseconds: 600));
            await _golden(t, 'automations_inbox_$tag', sz);
          });
          testWidgets('approval sheet $tag ${sz.width.toInt()}', (t) async {
            await _size(t, sz);
            final src = MockAutomationsSource(now: _now, ar: ar);
            final item = (await src.load()).inbox.first;
            await t.pumpWidget(_shot(_app(
                Scaffold(body: ApprovalSheet(source: src, item: item)),
                ar: ar)));
            await t.pump(const Duration(milliseconds: 300));
            await _golden(t, 'approval_$tag', sz);
          });
          testWidgets('automation editor $tag ${sz.width.toInt()}', (t) async {
            await _size(t, sz);
            final src = MockAutomationsSource(now: _now, ar: ar);
            await t.pumpWidget(_shot(_app(
                Scaffold(
                    body: AutomationEditor(
                        source: src,
                        existing: (await src.load()).automations.first,
                        profiles: (await src.load()).profiles)),
                ar: ar)));
            await t.pump(const Duration(milliseconds: 300));
            await _golden(t, 'editor_$tag', sz);
          });
        }
      }
    });
  }

  // A stored shape the six frequencies cannot express: nothing is selected, the
  // row says what the automation actually is, and the only way to a cron is
  // picking a chip on purpose.
  testWidgets('one-shot: no chip selected, the row says once', (t) async {
    final src = _OneShotSource();
    await _size(t, const Size(390, 844));
    final data = await src.load();
    await t.pumpWidget(_shot(_app(
        Scaffold(
            body: AutomationEditor(
                source: src, existing: data.automations.first, now: _shotNow)),
        ar: false)));
    await t.pump(const Duration(milliseconds: 300));
    expect(find.byKey(const Key('sched-stored')), findsOneWidget);
    expect(find.byKey(const Key('sched-time')), findsNothing,
        reason: 'no frequency, so no time control that would convert it');
    await _golden(t, 'editor_oneshot_en', const Size(390, 844));
    // Picking a frequency is the deliberate conversion: the stored line goes
    // away and the time control appears, so the user can see what they did.
    await t.ensureVisible(find.byKey(const Key('sched-monthly')));
    await t.tap(find.byKey(const Key('sched-monthly')));
    await t.pump();
    expect(find.byKey(const Key('sched-stored')), findsNothing);
    expect(find.byKey(const Key('sched-time')), findsOneWidget);
  });

  testWidgets('one-shot list row says once', (t) async {
    final src = _OneShotSource();
    await _size(t, const Size(390, 844));
    await t.pumpWidget(_shot(_app(
        AutomationsScreen(source: src, now: _shotNow),
        ar: false)));
    await t.pump(const Duration(milliseconds: 400));
    await t.pump(const Duration(milliseconds: 600));
    expect(find.textContaining('Once '), findsOneWidget);
    await _golden(t, 'automations_oneshot_en', const Size(390, 844));
  });

  // ---- behaviour ----
  testWidgets(
      'rewind sheet: 4 tiles at least 44 high, conflict gates confirm, apply sends choice',
      (t) async {
    await _size(t, _sizes[0]);
    final src = MockRewindSource();
    await t.pumpWidget(_app(Scaffold(
        body: RewindSheet(
            source: src,
            turn: RewindTurnInfo(id: 't2', title: 'x', time: _now)))));
    await t.pump(const Duration(milliseconds: 300));
    for (final a in RewindAction.values) {
      expect(t.getSize(find.byKey(Key('rewind-${a.name}'))).height,
          greaterThanOrEqualTo(44));
    }
    ReevButton confirm() =>
        t.widget<ReevButton>(find.byKey(const Key('rewind-confirm')));
    expect(confirm().onPressed, isNull,
        reason: 'conflict must be resolved first');
    await t.ensureVisible(find.text('Keep both').first);
    await t.tap(find.text('Keep both').first);
    await t.pump();
    expect(confirm().onPressed, isNotNull);
    await t.tap(find.byKey(const Key('rewind-confirm')));
    await t.pumpAndSettle();
    expect(src.applied, ['t2:restoreAll:3:keepBoth']);
  });

  testWidgets('rewind sheet: conversation-only skips the dry run', (t) async {
    await _size(t, _sizes[0]);
    final src = MockRewindSource();
    await t.pumpWidget(_app(Scaffold(
        body: RewindSheet(
            source: src,
            turn: RewindTurnInfo(id: 't1', title: 'x', time: _now)))));
    await t.pump(const Duration(milliseconds: 300));
    await t.tap(find.byKey(const Key('rewind-conversationOnly')));
    await t.pump(const Duration(milliseconds: 300));
    expect(find.byKey(const Key('rewind-conflict')), findsNothing);
    expect(
        t.widget<ReevButton>(find.byKey(const Key('rewind-confirm'))).onPressed,
        isNotNull);
  });

  testWidgets(
      'swipe on a message toward the end edge fires rewind (ltr and rtl)',
      (t) async {
    for (final ar in [false, true]) {
      var n = 0;
      await t.pumpWidget(_app(
          Scaffold(
              body: SwipeToRewind(
                  onRewind: () => n++,
                  child: const SizedBox(height: 80, child: Text('hi')))),
          ar: ar));
      await t.drag(
          find.byKey(const Key('swipe-rewind')), Offset(ar ? -120 : 120, 0));
      await t.pump();
      expect(n, 1, reason: 'ar=$ar');
      await t.drag(
          find.byKey(const Key('swipe-rewind')), Offset(ar ? 120 : -120, 0));
      await t.pump();
      expect(n, 1, reason: 'wrong direction must not fire');
    }
  });

  testWidgets(
      'usage: budget over limit shows over-budget text, wifi toggle persists',
      (t) async {
    await _size(t, _sizes[1]);
    final src = MockUsageSource();
    await t.pumpWidget(_app(UsageScreen(source: src)));
    await t.pump(const Duration(milliseconds: 800));
    await t.scrollUntilVisible(find.text('Over budget'), 300,
        scrollable: find.byType(Scrollable).first);
    expect(find.text('Over budget'), findsOneWidget);
    await t.scrollUntilVisible(find.byKey(const Key('wifi-only')), 300,
        scrollable: find.byType(Scrollable).first);
    await t.tap(find.byKey(const Key('wifi-only')));
    await t.pump();
    expect(src.wifiOnly, isFalse);
  });

  testWidgets('usage: empty and error states', (t) async {
    await t.pumpWidget(_app(UsageScreen(source: MockUsageSource(empty: true))));
    await t.pump(const Duration(milliseconds: 600));
    expect(find.text('No usage yet'), findsOneWidget);
    await t.pumpWidget(_app(UsageScreen(
        key: const Key('u2'), source: MockUsageSource(fail: true))));
    await t.pump(const Duration(milliseconds: 600));
    expect(find.text('Could not load usage'), findsOneWidget);
  });

  testWidgets('subagents: stream updates the tree and summary', (t) async {
    final src = MockSubagentSource(initial: MockSubagentSource.sample());
    await t.pumpWidget(_app(SubagentsScreen(source: src)));
    await t.pump(const Duration(milliseconds: 300));
    expect(find.textContaining('2 running'), findsOneWidget);
    src.emit(const [
      ReevSubagent(id: 'a', name: 'Explore', status: ReevSubagentStatus.done)
    ]);
    await t.pump(const Duration(milliseconds: 300));
    expect(find.textContaining('0 running, 1 done'), findsOneWidget);
  });

  testWidgets(
      'automations: honest labels, inbox badge, approve shows exact command',
      (t) async {
    await _size(t, _sizes[1]);
    final src = MockAutomationsSource(now: _now);
    await t.pumpWidget(_app(AutomationsScreen(source: src, now: _now)));
    await t.pump(const Duration(milliseconds: 400));
    expect(find.textContaining('2 missed'), findsOneWidget);
    expect(find.textContaining('Paused'), findsOneWidget,
        reason: 'disabled automation shows no invented next run');
    expect(find.byKey(const Key('inbox-badge')), findsOneWidget);
    await t.tap(find.byKey(const Key('tab-inbox')));
    await t.pump(const Duration(milliseconds: 300));
    await t.tap(find.byKey(const Key('inbox-i1')));
    await t.pumpAndSettle();
    expect(find.text('rm -rf build/ .dart_tool/ && flutter pub get'),
        findsOneWidget);
    await t.tap(find.byKey(const Key('approval-approve')));
    await t.pumpAndSettle();
    expect(src.log, containsAll(['read:i1', 'approve:i1']));
  });

  testWidgets('automation editor validates, then saves', (t) async {
    await _size(t, _sizes[1]);
    final src = MockAutomationsSource(now: _now, empty: true);
    await t.pumpWidget(_app(Scaffold(body: AutomationEditor(source: src))));
    await t.pump(const Duration(milliseconds: 300));
    await t.ensureVisible(find.byKey(const Key('auto-save')));
    await t.tap(find.byKey(const Key('auto-save')));
    await t.pump();
    expect(find.text('Name is required'), findsOneWidget);
    expect(src.log, isEmpty);
    await t.enterText(find.byKey(const Key('auto-name')), 'Lint nightly');
    await t.enterText(find.byKey(const Key('auto-prompt')), 'Run lint');
    await t.ensureVisible(find.byKey(const Key('auto-save')));
    await t.tap(find.byKey(const Key('auto-save')));
    await t.pump();
    expect(src.log.single, startsWith('save:new-'));
  });

  testWidgets('custom frequency needs a valid cron expression', (t) async {
    await _size(t, _sizes[1]);
    final src = MockAutomationsSource(now: _now, empty: true);
    await t.pumpWidget(_app(Scaffold(body: AutomationEditor(source: src))));
    await t.pump(const Duration(milliseconds: 300));
    await t.enterText(find.byKey(const Key('auto-name')), 'Custom nightly');
    await t.enterText(find.byKey(const Key('auto-prompt')), 'Run it');
    // Custom is the only frequency that needs an expression typed in.
    expect(find.byKey(const Key('auto-cron')), findsNothing);
    await t.ensureVisible(find.byKey(const Key('sched-custom')));
    await t.tap(find.byKey(const Key('sched-custom')));
    await t.pump();
    expect(find.byKey(const Key('auto-cron')), findsOneWidget);
    expect(find.byKey(const Key('sched-time')), findsNothing,
        reason: 'a custom expression carries its own time');
    await t.enterText(find.byKey(const Key('auto-cron')), 'nonsense');
    await t.ensureVisible(find.byKey(const Key('auto-save')));
    await t.tap(find.byKey(const Key('auto-save')));
    await t.pump();
    expect(src.log, isEmpty,
        reason: 'an expression the host would refuse is never sent');
    expect(find.text('Use 5 fields, e.g. 0 9 * * 1-5'), findsOneWidget);
    await t.enterText(find.byKey(const Key('auto-cron')), '0 9 * * 1,3');
    await t.ensureVisible(find.byKey(const Key('auto-save')));
    await t.tap(find.byKey(const Key('auto-save')));
    await t.pump();
    expect(src.log.single, startsWith('save:new-'));
  });

  testWidgets('tap targets and labels (screens, ltr + rtl)', (t) async {
    final h = t.ensureSemantics();
    for (final ar in [false, true]) {
      await _size(t, _sizes[1]);
      for (final home in <Widget>[
        RewindScreen(source: MockRewindSource(), now: _now),
        UsageScreen(source: MockUsageSource()),
        AutomationsScreen(source: MockAutomationsSource(now: _now), now: _now),
      ]) {
        await t.pumpWidget(
            _app(KeyedSubtree(key: UniqueKey(), child: home), ar: ar));
        await t.pump(const Duration(milliseconds: 800));
        await expectLater(t, meetsGuideline(labeledTapTargetGuideline));
        await expectLater(
            t, meetsGuideline(iOSTapTargetGuideline)); // 44, the project floor
      }
    }
    h.dispose();
  });
}

/// One automation in a shape the picker cannot express: a one-shot `runAt`.
class _OneShotSource implements AutomationsSource {
  static final _at = _shotAt;
  final log = <String>[];
  @override
  Future<AutomationsData> load() async => AutomationsData(
        automations: [
          Automation(
              id: 'os1',
              name: 'One-off deploy',
              prompt: 'Deploy the release branch.',
              schedule: AutomationSchedule(null,
                  other: {'runAt': _at.millisecondsSinceEpoch}),
              nextRunAt: _at),
        ],
      );
  @override
  Future<void> save(Automation a) async => log.add('save:${a.id}');
  @override
  Future<void> setEnabled(String id, bool enabled) async {}
  @override
  Future<void> markRead(String inboxId) async {}
  @override
  Future<void> delete(String id) async {}
  @override
  Future<AutomationSettings> loadSettings() async =>
      const AutomationSettings();
  @override
  Future<void> saveSettings(AutomationSettings settings) async {}
  @override
  Future<void> decide(String inboxId, {required bool approve}) async {}
}
