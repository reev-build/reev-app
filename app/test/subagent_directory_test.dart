import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_app/shell/subagent_directory_pane.dart';
import 'package:reev_app/shell/subagents_hub.dart';
import 'package:reev_state/reev_state.dart';

/// d235: the subagent directory (reference SubagentDirectorySidePane). The
/// hub returns live and ended runs in one list with no cursor, so the split
/// is client-side, and each child's live phase arrives on the engine's single
/// `state/updated` notification keyed by its session id.
Future<void> _pumpPane(WidgetTester t,
    {Locale locale = const Locale('en'),
    double textScale = 1,
    ValueChanged<String>? onOpen}) async {
  t.view.physicalSize = const Size(390 * 2, 844 * 2);
  t.view.devicePixelRatio = 2;
  addTearDown(t.view.reset);
  await t.pumpWidget(ProviderScope(
    overrides: [hostRpcProvider.overrideWith((_) => _directoryRpc)],
    child: MaterialApp(
      debugShowCheckedModeBanner: false,
      locale: locale,
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: AppL10n.delegates,
      theme: ReevTheme.zaiDark(),
      builder: (c, child) => MediaQuery(
        data: MediaQuery.of(c).copyWith(textScaler: TextScaler.linear(textScale)),
        child: child!,
      ),
      home: Scaffold(
        body: SubagentDirectoryPane(
          parentSessionId: 'p1',
          onOpenChild: onOpen ?? (_) {},
        ),
      ),
    ),
  ));
  for (var i = 0; i < 6; i++) {
    await t.pump(const Duration(milliseconds: 100));
  }
}

Future<Object?> _directoryRpc(String m, Map<String, dynamic> p) async {
  if (m == 'host/subagent-runs/list') {
    return {
      'runs': [
        {
          'id': 'r1',
          'name': 'Map the settings lane',
          'state': 'running',
          'childSessionId': 'c1',
          'parentSessionId': 'p1',
        },
        {
          'id': 'r2',
          'name': 'Dig through the logs',
          'state': 'done',
          'childSessionId': 'c2',
          'parentSessionId': 'p1',
        },
      ]
    };
  }
  if (m == 'host/subagent-runs/policyGet') return {'thresholdPct': 40};
  return null;
}

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('a row opens its own child session, by childSessionId',
      (t) async {
    final opened = <String>[];
    await _pumpPane(t, onOpen: opened.add);
    expect(find.text('Running · 1'), findsOneWidget);
    expect(find.text('Ended · 1'), findsOneWidget);
    await t.tap(find.text('Map the settings lane'));
    expect(opened, ['c1']);
    expect(t.takeException(), isNull);
  });

  testWidgets('a live phase reads in the reader\'s language, with its queue',
      (t) async {
    await _pumpPane(t);
    final c = ProviderScope.containerOf(
        t.element(find.byType(SubagentDirectoryPane)));
    c.read(subagentRunsProvider.notifier).handleEvent(ReevEvent('host/event', {
      'channel': 'zcode-session',
      'event': 'state/updated',
      'data': {'sessionId': 'c1', 'phase': 'running', 'queueLength': 2},
    }));
    for (var i = 0; i < 4; i++) {
      await t.pump(const Duration(milliseconds: 100));
    }
    expect(find.text('Working · 2 queued'), findsOneWidget);
    expect(t.takeException(), isNull);
  });

  testWidgets('an unknown phase falls back to the wire string', (t) async {
    await _pumpPane(t);
    final c = ProviderScope.containerOf(
        t.element(find.byType(SubagentDirectoryPane)));
    c.read(subagentRunsProvider.notifier).handleEvent(ReevEvent('host/event', {
      'channel': 'zcode-session',
      'event': 'state/updated',
      'data': {'sessionId': 'c1', 'phase': 'streaming'},
    }));
    for (var i = 0; i < 4; i++) {
      await t.pump(const Duration(milliseconds: 100));
    }
    expect(find.text('streaming'), findsOneWidget);
    expect(t.takeException(), isNull);
  });

  testWidgets('the pane holds up at 2.0x in both directions', (t) async {
    await _pumpPane(t, textScale: 2);
    expect(t.takeException(), isNull);
    await _pumpPane(t, locale: const Locale('ar'), textScale: 2);
    expect(t.takeException(), isNull);
  });

  test('every wire status maps to the row the directory draws', () {
    expect(subagentRowStatusFor('running'), SubagentRowStatus.running);
    expect(subagentRowStatusFor('pending'), SubagentRowStatus.waiting);
    expect(subagentRowStatusFor('stopping'), SubagentRowStatus.stopping);
    expect(subagentRowStatusFor('stopped'), SubagentRowStatus.cancelled);
    expect(subagentRowStatusFor('done'), SubagentRowStatus.success);
    expect(subagentRowStatusFor('failed'), SubagentRowStatus.failed);
    expect(subagentRowStatusFor('handedOff'), SubagentRowStatus.handedOff);
    expect(subagentRowStatusFor('handed_off'), SubagentRowStatus.handedOff);
    expect(subagentRowStatusFor('blocked'), SubagentRowStatus.blocked);
    expect(subagentRowStatusFor('lost'), SubagentRowStatus.lost);
    // A status the wire adds later is not live. It draws as unknown, which is
    // what keeps a state this build cannot judge from showing a Stop control.
    expect(subagentRowStatusFor(''), SubagentRowStatus.unknown);
    expect(subagentRowStatusFor('something-new'), SubagentRowStatus.unknown);
  });

  test('state/updated is recognised in both shapes the hub sends', () {
    expect(
        isStateUpdatedEvent(
            const ReevEvent('state/updated', {'sessionId': 'c1'})),
        isTrue);
    expect(
        isStateUpdatedEvent(const ReevEvent('host/event', {
          'channel': 'zcode-session',
          'event': 'state/updated',
          'data': {'sessionId': 'c1'},
        })),
        isTrue);
    expect(
        isStateUpdatedEvent(const ReevEvent('host/event', {
          'channel': 'subagent',
          'event': 'lifecycle',
          'data': {'childSessionId': 'c1'},
        })),
        isFalse);
  });

  test('the run list splits into running and ended with no second call',
      () async {
    final calls = <String>[];
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      calls.add(m);
      if (m == 'host/subagent-runs/list') {
        return {
          'runs': [
            {
              'id': 'r1',
              'name': 'Nightly API sweep',
              'state': 'running',
              'childSessionId': 'c1',
              'parentSessionId': 'p1',
            },
            {
              'id': 'r2',
              'name': 'Dig through logs',
              'state': 'done',
              'childSessionId': 'c2',
              'parentSessionId': 'p1',
            },
            {
              'id': 'r3',
              'name': 'Old failure',
              'state': 'failed',
              'childSessionId': 'c3',
            },
          ]
        };
      }
      if (m == 'host/subagent-runs/policyGet') return {'thresholdPct': 40};
      return null;
    }

    final c = ProviderContainer(
        overrides: [hostRpcProvider.overrideWith((_) => rpc)]);
    addTearDown(c.dispose);
    c.read(subagentRunsProvider);
    for (var i = 0; i < 6; i++) {
      await Future<void>.delayed(Duration.zero);
    }
    final s = c.read(subagentRunsProvider);
    expect(s.running.map((e) => e.sessionId), ['c1']);
    expect(s.ended.map((e) => e.sessionId), ['c2', 'c3']);
    // Ended rows come back with the same list: the reference's show-more has
    // nothing to page here.
    expect(calls.where((m) => m == 'host/subagent-runs/list').length, 1);
  });

  test('a child state/updated lands on that child row only, without a refetch',
      () async {
    final calls = <String>[];
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      calls.add(m);
      if (m == 'host/subagent-runs/list') {
        return {
          'runs': [
            {
              'id': 'r1',
              'name': 'Sweep',
              'state': 'running',
              'childSessionId': 'c1',
              'parentSessionId': 'p1',
            },
            {
              'id': 'r2',
              'name': 'Dig',
              'state': 'running',
              'childSessionId': 'c2',
              'parentSessionId': 'p1',
            },
          ]
        };
      }
      if (m == 'host/subagent-runs/policyGet') return {'thresholdPct': 40};
      return null;
    }

    final c = ProviderContainer(
        overrides: [hostRpcProvider.overrideWith((_) => rpc)]);
    addTearDown(c.dispose);
    c.read(subagentRunsProvider);
    for (var i = 0; i < 6; i++) {
      await Future<void>.delayed(Duration.zero);
    }
    final n = c.read(subagentRunsProvider.notifier);
    final lists = calls.where((m) => m == 'host/subagent-runs/list').length;

    n.handleEvent(const ReevEvent('host/event', {
      'channel': 'zcode-session',
      'event': 'state/updated',
      'data': {'sessionId': 'c1', 'phase': 'editing', 'queueLength': 2},
    }));

    final s = c.read(subagentRunsProvider);
    final c1 = s.runs.firstWhere((r) => r.sessionId == 'c1');
    final c2 = s.runs.firstWhere((r) => r.sessionId == 'c2');
    expect(c1.phase, 'editing');
    expect(c1.queueLength, 2);
    expect(c2.phase, isEmpty);
    expect(c2.queueLength, isNull);
    expect(calls.where((m) => m == 'host/subagent-runs/list').length, lists);
  });

  test('a lifecycle push stamps the child row with its time', () async {
    final calls = <String>[];
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      calls.add(m);
      if (m == 'host/subagent-runs/list') {
        return {
          'runs': [
            {
              'id': 'r1',
              'name': 'Sweep',
              'state': 'running',
              'childSessionId': 'c1',
            },
          ]
        };
      }
      if (m == 'host/subagent-runs/policyGet') return {'thresholdPct': 40};
      return null;
    }

    final c = ProviderContainer(
        overrides: [hostRpcProvider.overrideWith((_) => rpc)]);
    addTearDown(c.dispose);
    c.read(subagentRunsProvider);
    for (var i = 0; i < 6; i++) {
      await Future<void>.delayed(Duration.zero);
    }
    final n = c.read(subagentRunsProvider.notifier);
    n.handleEvent(const ReevEvent('subagent/lifecycle', {
      'parentSessionId': 'p1',
      'childSessionId': 'c1',
      'runId': 'r1',
      'title': 'Sweep',
      'status': 'running',
      'at': 1760000000,
    }));
    for (var i = 0; i < 6; i++) {
      await Future<void>.delayed(Duration.zero);
    }
    final row = c.read(subagentRunsProvider).runs.first;
    // Seconds on the wire are read as seconds, not as 1970 millis.
    expect(row.atMs, 1760000000000);
  });
}
