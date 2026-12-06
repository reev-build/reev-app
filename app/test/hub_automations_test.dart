import 'package:flutter_test/flutter_test.dart';
import 'package:reev_session_pane/reev_session_pane.dart';
import 'package:reev_app/shell/marketplace_hub.dart';

void main() {
  test('scheduler list/save/toggle map to the pane model and the wire shape', () async {
    final calls = <String, Map<String, dynamic>>{};
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      calls[m] = p;
      return switch (m) {
        'host/scheduler/list' => {
            'automations': [
              {
                'id': 'a1',
                'name': 'Nightly',
                'prompt': 'run tests',
                'workspace': '/w',
                'schedule': {
                  'rule': {'unit': 'weekly', 'interval': 1, 'hour': 9, 'minute': 30, 'anchorAt': 1, 'weekdays': [1, 2, 3, 4, 5]},
                  'tzOffsetMin': 120,
                },
                'budget': {'maxTurns': 9, 'maxTokens': 9, 'maxUsd': 2},
                'enabled': true,
                'nextRunMs': 1000,
                'lastRun': {'status': 'ok'},
              },
              {'id': 'c1', 'name': 'Cron', 'prompt': 'p', 'workspace': '/w', 'schedule': {'cron': '0 9 * * *', 'tzOffsetMin': 120}, 'budget': {'maxUsd': 1}},
            ],
          },
        'host/scheduler/runs' => {
            'runs': [
              {'runId': 'r1', 'automationId': 'a1', 'status': 'missed', 'scheduledMs': 5},
              {'runId': 'r2', 'automationId': 'a1', 'status': 'ok', 'finishedMs': 9, 'summary': 'done', 'read': false},
            ],
            'unread': 1,
          },
        _ => {},
      };
    }

    final s = HubAutomationsSource(() => rpc, () => '/ws', nowMs: () => 42);
    final d = await s.load();
    expect(calls['host/scheduler/list'], {'nowMs': 42});
    expect(d.automations.first.schedule.frequency, ScheduleFrequency.weekdays);
    expect(d.automations.first.schedule.hour, 9);
    expect(d.automations.first.missedRuns, 1);
    expect(d.inbox.single.kind, InboxKind.result);
    // untouched cron schedule is sent back unchanged
    await s.save(d.automations[1]);
    expect((calls['host/scheduler/save']!['automation'] as Map)['schedule'], {'cron': '0 9 * * *', 'tzOffsetMin': 120});
    // new automation with a daily preset: one shape on the way out, the cron
    // expression the store keeps
    await s.save(const Automation(id: 'new-1', name: 'n', prompt: 'p', schedule: AutomationSchedule(ScheduleFrequency.daily, hour: 7, minute: 15)));
    final a = calls['host/scheduler/save']!['automation'] as Map;
    expect(a.containsKey('id'), isFalse);
    expect(a['workspace'], '/ws');
    expect((a['schedule'] as Map)['cron'], '15 7 * * *');
    expect((a['schedule'] as Map).containsKey('rule'), isFalse);
    expect(a['budget']['maxUsd'], 1.0);
    expect(a.containsKey('maxRuns'), isFalse);
    await s.setEnabled('a1', false);
    expect(calls['host/scheduler/setEnabled'], {'id': 'a1', 'enabled': false});
  });

  test('delete and settings go to the scheduler', () async {
    final calls = <String, Map<String, dynamic>>{};
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      calls[m] = p;
      return null;
    }

    final src = HubAutomationsSource(() => rpc, () => '/w');
    await src.delete('a1');
    expect(calls['host/scheduler/delete'], {'id': 'a1'});
    await src.saveSettings(const AutomationSettings(maxConcurrent: 2, muted: true));
    expect(calls['host/scheduler/settings'], {'maxConcurrent': 2, 'muted': true});
    expect((await src.loadSettings()).muted, isTrue);
  });

  // The round trip that matters: a monthly automation arrives as its 5-field
  // expression, renders as Monthly, and an edit to the hour saves a valid cron
  // on the same day of the month - not a rewritten schedule and not a rule.
  test('a monthly automation loads, renders and saves as its expression', () async {
    final calls = <String, Map<String, dynamic>>{};
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      calls[m] = p;
      return switch (m) {
        'host/scheduler/list' => {
            'automations': [
              {
                'id': 'm1',
                'name': 'Monthly report',
                'prompt': 'p',
                'workspace': '/w',
                'schedule': {'cron': '0 9 15 * *', 'tzOffsetMin': 120},
                'budget': {'maxUsd': 1},
              },
            ],
          },
        _ => {},
      };
    }

    final s = HubAutomationsSource(() => rpc, () => '/ws', nowMs: () => 42);
    final d = await s.load();
    final a = d.automations.single;
    expect(a.schedule.frequency, ScheduleFrequency.monthly);
    expect(a.schedule.dayOfMonth, 15);
    expect(a.schedule.label(ScreenStrings('en')), 'Monthly 15 09:00');

    // untouched: the stored expression goes back byte for byte
    await s.save(a);
    expect((calls['host/scheduler/save']!['automation'] as Map)['schedule'],
        {'cron': '0 9 15 * *', 'tzOffsetMin': 120});

    // hour edited: still monthly, still the 15th
    await s.save(Automation(
        id: a.id,
        name: a.name,
        prompt: a.prompt,
        schedule: AutomationSchedule(a.schedule.frequency,
            hour: 18, minute: 0, cronExpr: a.schedule.cronExpr)));
    expect(((calls['host/scheduler/save']!['automation'] as Map)['schedule']
        as Map)['cron'], '0 18 15 * *');
  });

  // A one-shot is a shape the picker cannot express. It must survive a save
  // untouched, and only picking a frequency may turn it into a cron.
  test('a one-shot keeps its runAt through a save', () async {
    final calls = <String, Map<String, dynamic>>{};
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      calls[m] = p;
      return switch (m) {
        'host/scheduler/list' => {
            'automations': [
              {
                'id': 'o1',
                'name': 'One-off',
                'prompt': 'p',
                'workspace': '/w',
                'schedule': {'runAt': 1765000000000},
                'budget': {'maxUsd': 1},
              },
            ],
          },
        _ => {},
      };
    }

    final s = HubAutomationsSource(() => rpc, () => '/ws', nowMs: () => 42);
    final a = (await s.load()).automations.single;
    expect(a.schedule.frequency, isNull);
    await s.save(a);
    expect((calls['host/scheduler/save']!['automation'] as Map)['schedule'],
        {'runAt': 1765000000000});
    // picking a frequency is the deliberate conversion
    await s.save(Automation(
        id: a.id,
        name: a.name,
        prompt: a.prompt,
        schedule: const AutomationSchedule(ScheduleFrequency.daily, hour: 9)));
    expect(
        ((calls['host/scheduler/save']!['automation'] as Map)['schedule']
            as Map)['cron'],
        '0 9 * * *');
  });

  // The mechanism must not be keyed to runAt: an interval and a shape from a
  // future version go back byte for byte too.
  test('every unsupported shape is kept, not just the one-shot', () async {
    for (final shape in <Map<String, dynamic>>[
      {'intervalMin': 30},
      {'everyNthMoon': 2},
    ]) {
      final calls = <String, Map<String, dynamic>>{};
      Future<Object?> rpc(String m, Map<String, dynamic> p) async {
        calls[m] = p;
        return switch (m) {
          'host/scheduler/list' => {
              'automations': [
                {
                  'id': 'x1',
                  'name': 'X',
                  'prompt': 'p',
                  'workspace': '/w',
                  'schedule': shape,
                  'budget': {'maxUsd': 1},
                },
              ],
            },
          _ => {},
        };
      }

      final s = HubAutomationsSource(() => rpc, () => '/ws', nowMs: () => 42);
      final a = (await s.load()).automations.single;
      expect(a.schedule.frequency, isNull, reason: '$shape');
      await s.save(a);
      expect((calls['host/scheduler/save']!['automation'] as Map)['schedule'],
          shape,
          reason: '$shape');
    }
  });
}
