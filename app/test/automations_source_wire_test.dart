import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/l10n/date_symbols.dart' show initDateSymbols;
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_app/shell/marketplace_hub.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart' show ReevL10n;
import 'package:reev_session_pane/reev_session_pane.dart'
    show Automation, AutomationSchedule, AutomationsScreen, InboxKind, ScheduleFrequency;

/// The scheduler channel is a plain Service: it reads one object, and a call it does
/// not answer is a bug in the caller, not something to fake. The `workflow` channel's
/// argument-array contract is covered in saved_workflows_wire_test.dart.
class _Hub {
  final calls = <String>[];
  final sent = <String, Object?>{};
  List<Object?> automations = const [];
  List<Object?> runs = const [];
  List<Object?> templates = const [];

  Future<Object?> call(String method, Map<String, dynamic> params) async {
    calls.add(method);
    sent[method] = params;
    switch (method.split('/')[2]) {
      case 'list':
        return {'automations': automations};
      case 'runs':
        return {'runs': runs, 'unread': 0};
      case 'templates':
        return {'templates': templates};
      case 'save':
        return {'automation': params['automation']};
      case 'markRead':
        return null;
    }
    throw UnimplementedError('the source called $method');
  }
}

Widget _app(_Hub hub) => ProviderScope(
      overrides: [hostRpcProvider.overrideWithValue(hub.call)],
      child: MaterialApp(
        theme: ReevTheme.zaiDark(),
        locale: const Locale('en'),
        supportedLocales: AppL10n.supportedLocales,
        localizationsDelegates: AppL10n.delegates,
        home: Scaffold(
          body: AutomationsScreen(
            source: HubAutomationsSource(() => hub.call, () => '/w'),
          ),
        ),
      ),
    );

Map<String, Object?> _stored({String profile = 'readonly'}) => {
      'id': 'a1',
      'name': 'Nightly',
      'prompt': 'Build it',
      'workspace': '/w',
      'schedule': {'cron': '0 2 * * *', 'tzOffsetMin': 120},
      'budget': {'maxTurns': 50, 'maxTokens': 2000000, 'maxUsd': 1},
      'permissionProfile': profile,
      'enabled': true,
      'lastRunMs': 1000,
      'nextRunMs': 2000,
    };

/// The host's own template shape (scheduler.rs:385-395): name, prompt, schedule,
/// profile and cap, and no description.
Map<String, Object?> _template() => {
      'name': 'CI flaky test fix',
      'prompt': 'Find flaky tests and fix the cause.',
      'workspace': '/w',
      'schedule': {'cron': '0 3 * * 1-5'},
      'permissionProfile': 'acceptEdits',
      'budget': {'maxTurns': 60, 'maxTokens': 400000, 'maxUsd': 2.0},
      'enabled': false,
    };

void main() {
  testWidgets('the create sheet offers the host templates, with the profile and cap they carry',
      (t) async {
    // One stored automation keeps the empty state, and its breathing panda, out of the
    // way; the template row is drawn on the same tab either way.
    final hub = _Hub()
      ..automations = [_stored()]
      ..templates = [_template()];
    await t.pumpWidget(_app(hub));
    await t.pumpAndSettle();

    expect(hub.sent['host/scheduler/templates'], {'workspace': '/w'});
    expect(find.byKey(const Key('templates-row')), findsOneWidget);

    await t.tap(find.byKey(const Key('tpl-0')));
    await t.pumpAndSettle();
    expect(find.text('Find flaky tests and fix the cause.'), findsOneWidget);

    // A template carries no offset, so the hub fills in the machine's
    // (marketplace_hub.dart:297, `DateTime.now().timeZoneOffset.inMinutes`). The
    // expectation is computed the same way rather than written down: a literal 120
    // here was the author's +02:00 and failed on every UTC runner. It stays an exact
    // assertion - only where the number comes from changed.
    final expectedOffset = DateTime.now().timeZoneOffset.inMinutes;
    await t.tap(find.byKey(const Key('auto-save')));
    await t.pumpAndSettle();

    final sent = hub.sent['host/scheduler/save'] as Map<String, Object?>;
    final automation = sent['automation'] as Map<String, Object?>;
    expect(automation['permissionProfile'], 'acceptEdits');
    expect((automation['budget'] as Map)['maxUsd'], 2.0);
    expect(automation['schedule'],
        {'cron': '0 3 * * 1-5', 'tzOffsetMin': expectedOffset});
  });

  test('an edit keeps the stored profile instead of dropping it', () async {
    final hub = _Hub()..automations = [_stored(profile: 'acceptEdits')];
    final source = HubAutomationsSource(() => hub.call, () => '/w');
    final data = await source.load();

    // The picker's own list has to contain it, or no chip is selected in the form.
    expect(data.profiles, contains('acceptEdits'));
    expect(data.automations.single.profile, 'acceptEdits');

    await source.save(data.automations.single.copyWith(name: 'Renamed'));
    final sent = hub.sent['host/scheduler/save'] as Map<String, Object?>;
    expect((sent['automation'] as Map)['permissionProfile'], 'acceptEdits');
  });

  test('a new automation names the host profile it will run under', () async {
    final hub = _Hub();
    final source = HubAutomationsSource(() => hub.call, () => '/w');
    await source.save(const Automation(
      id: 'new-1',
      name: 'Sweep',
      prompt: 'Sweep it',
      schedule: AutomationSchedule(ScheduleFrequency.daily, hour: 9),
    ));
    final sent = hub.sent['host/scheduler/save'] as Map<String, Object?>;
    // Omitting it made the host fall back to `readonly` (scheduler.rs:73) without
    // saying so; `default` is not one of its PROFILES (scheduler.rs:14) either.
    expect((sent['automation'] as Map)['permissionProfile'], 'readonly');
  });

  test('allowBypass is carried back only while the profile is unchanged', () async {
    final hub = _Hub()
      ..automations = [
        {..._stored(profile: 'bypassPermissions'), 'allowBypass': true},
      ];
    final source = HubAutomationsSource(() => hub.call, () => '/w');
    final data = await source.load();

    await source.save(data.automations.single.copyWith(name: 'Renamed'));
    var sent = hub.sent['host/scheduler/save'] as Map<String, Object?>;
    expect((sent['automation'] as Map)['allowBypass'], true);

    await source.save(data.automations.single.copyWith(profile: 'readonly'));
    sent = hub.sent['host/scheduler/save'] as Map<String, Object?>;
    expect((sent['automation'] as Map).containsKey('allowBypass'), isFalse);
  });

  testWidgets('a run waiting on approval is shown as blocked and opens no sheet', (t) async {
    final hub = _Hub()
      ..automations = [_stored()]
      ..runs = [
        {
          'automationId': 'a1',
          'runId': 'run-9',
          'status': 'needs_approval',
          'scheduledMs': 1000,
          'what': 'rm -rf build/ .dart_tool/',
          'read': false,
        },
      ];
    await t.pumpWidget(_app(hub));
    await t.pumpAndSettle();

    final source = HubAutomationsSource(() => hub.call, () => '/w');
    final data = await source.load();
    expect(data.inbox.single.kind, InboxKind.blocked);
    expect(data.inbox.single.body, 'rm -rf build/ .dart_tool/');

    await t.tap(find.byKey(const Key('tab-inbox')));
    await t.pumpAndSettle();
    expect(find.byKey(const Key('inbox-run-9')), findsOneWidget);
    expect(find.textContaining('Needs approval'), findsOneWidget);

    await t.tap(find.byKey(const Key('inbox-run-9')));
    await t.pumpAndSettle();
    // Nothing to act with: the scheduler has no approve/deny command (rpc.rs:1253-1290).
    expect(find.byKey(const Key('approval-approve')), findsNothing);
    expect(find.byKey(const Key('approval-deny')), findsNothing);
  });

  // The run history used to print `DateTime.toString().substring(0, 16)`: a
  // left-to-right ISO stamp, in English, in the middle of an Arabic row. The row
  // already asks firstStrongDirection() for the label's direction
  // (reev_automations.dart:180), so an Arabic label is laid out right to left; what
  // was missing was an Arabic label.
  test('a run time is written in the reader\'s language, not as an ISO stamp', () async {
    await initDateSymbols();
    final at = DateTime(2026, 12, 2, 17, 30);
    final iso = at.toLocal().toString().substring(0, 16);

    final en = runTimeLabel(at);
    final ar = runTimeLabel(at, locale: 'ar');

    expect(en, isNot(iso));
    expect(ar, isNot(iso));
    expect(en, contains('2026'));
    expect(RegExp(r'[A-Za-z]{3}').hasMatch(en), isTrue);
    expect(RegExp(r'[\u0600-\u06FF]').hasMatch(ar), isTrue);
    // Digit policy (reev_l10n digits.dart): Western digits in Arabic too, so the
    // ar_EG device locale cannot leak Eastern digits into the row.
    expect(RegExp(r'[\u0660-\u0669]').hasMatch(ar), isFalse);
  });

  test('the run history takes the labels its caller gives it', () async {
    final hub = _Hub()
      ..automations = [_stored()]
      ..runs = [
        {
          'automationId': 'a1',
          'runId': 'run-1',
          'status': 'ok',
          'scheduledMs': 1000,
          'durationMs': 312000,
        },
      ];
    final source = HubAutomationsSource(() => hub.call, () => '/w',
        formatRunTime: (at) => 'L:${at.millisecondsSinceEpoch}',
        formatRunDuration: (ms) => 'D:$ms');
    final data = await source.load();
    final run = data.runs.single.$2;
    expect(run.timeLabel, 'L:1000');
    expect(run.durationLabel, 'D:312000');
  });

  // The duration, in the reference's shape (packages/ui/src/settings/
  // automationFormat.ts:469): seconds under a minute, minutes and seconds above it,
  // and "-" while a run has no end yet - a running row that shows nothing reads as a
  // row the host forgot to fill, where "-" reads as a row with no end yet.
  test('a duration reads as the reference prints it, in both languages', () async {
    expect(runDurationLabel(null), '-');
    expect(runDurationLabel(3000), '3s');
    expect(runDurationLabel(312000), '5m 12s');
    // No hours branch, like the reference: a long run reads in minutes.
    expect(runDurationLabel(7200000), '120m 0s');

    final ar = await ReevL10n.delegate.load(const Locale('ar'));
    expect(runDurationLabel(3000, l10n: ar), '3 ث');
    expect(runDurationLabel(312000, l10n: ar), '5 د 12 ث');
  });
}
