import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_app/shell/host_services.dart' show hostRpcProvider;
import 'package:reev_app/shell/memory_proposal_dock.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_state/reev_state.dart' show ZcodeSessionEvent, parseZcodePush;

/// The dock's whole reason to exist: a proposal the engine emitted must arrive as a push,
/// render, and send the answer on a channel that exists. A golden cannot catch a surface
/// that was never joined to the wire, so every test here starts from the hub's own push
/// payload and ends at the argument shape the engine's RPC expects.
class FakeApi implements MemoryProposalApi {
  final List<(String, String)> calls = [];
  final Map<String, String> state = {};
  Object? undoThrows;
  Object? approveThrows;

  /// Mirrors `memwrite.rs` `take_proposal`: only a pending proposal can be approved or
  /// rejected, only a written one can be undone. A fake that accepts what the host
  /// refuses is how a dead surface stays green.
  @override
  Future<MemoryProposal?> approve(String id) async {
    calls.add(('approveMemory', id));
    if (approveThrows != null) throw approveThrows!;
    if (state[id] != 'pending') throw Exception('proposal is ${state[id]}');
    state[id] = 'written';
    return MemoryProposal(
        proposalId: id, sessionId: 's1', topic: 'prefs', text: 'x', redactions: 0, state: 'written', versionId: 'v1');
  }

  @override
  Future<MemoryProposal?> reject(String id) async {
    calls.add(('rejectMemory', id));
    if (state[id] != 'pending') throw Exception('proposal is ${state[id]}');
    state[id] = 'rejected';
    return MemoryProposal(
        proposalId: id, sessionId: 's1', topic: 'prefs', text: 'x', redactions: 0, state: 'rejected');
  }

  @override
  Future<MemoryProposal?> undo(String id) async {
    calls.add(('undoMemory', id));
    if (undoThrows != null) throw undoThrows!;
    if (state[id] != 'written') throw Exception('proposal is ${state[id]}');
    state[id] = 'undone';
    return MemoryProposal(
        proposalId: id, sessionId: 's1', topic: 'prefs', text: 'x', redactions: 0, state: 'undone');
  }

  @override
  Future<List<MemoryProposal>> pending(String sessionId) async {
    calls.add(('pendingMemory', sessionId));
    return const [];
  }

  @override
  Future<List<MemoryProposal>> pendingAll() async {
    calls.add(('pendingMemory', ''));
    return const [];
  }
}

/// The hub's push payload for a proposal, exactly as `AgentBackend::attach` shapes it:
/// `{sessionId, event:{type:'session.event', event:<engine envelope>}}`.
ZcodeSessionEvent push(String type, {bool undoable = false}) {
  final p = parseZcodePush({
    'sessionId': 's1',
    'event': {
      'type': 'session.event',
      'event': {
        'eventId': 'e1',
        'seq': 3,
        'sessionId': 's1',
        'timestamp': 1,
        'type': type,
        'payload': {
          'proposal': {
            'proposalId': 'mem_1',
            'sessionId': 's1',
            'workspaceKey': 'ws-1',
            'topic': 'prefs',
            'text': 'prefers Arabic replies',
            'redactions': 2,
            'state': type == 'memory.proposed' ? 'pending' : 'written',
            'versionId': type == 'memory.proposed' ? null : 'v1',
          },
          if (undoable) 'undoable': true,
        },
      },
    },
  });
  return p! as ZcodeSessionEvent;
}

Future<void> pumpDock(WidgetTester t, MemoryProposalsController c) async {
  t.view.physicalSize = const Size(400, 800);
  t.view.devicePixelRatio = 1;
  addTearDown(t.view.reset);
  await t.pumpWidget(MaterialApp(
    theme: ReevTheme.zaiDark(),
    locale: const Locale('en'),
    supportedLocales: AppL10n.supportedLocales,
    localizationsDelegates: AppL10n.delegates,
    home: Scaffold(body: MemoryProposalDock(controller: c)),
  ));
  await t.pump();
}

void main() {
  testWidgets('a proposal that arrived as a push renders, and allow answers it', (t) async {
    final api = FakeApi()..state['mem_1'] = 'pending';
    final c = MemoryProposalsController(sessionId: 's1', api: api);
    addTearDown(c.dispose);

    final event = MemoryProposalEvent.from(push('memory.proposed'));
    expect(event, isNotNull, reason: 'the push must parse into a proposal');
    c.ingest(event!);
    await pumpDock(t, c);

    expect(find.byKey(const Key('memory-proposal-dock')), findsOneWidget);
    expect(find.text('prefers Arabic replies'), findsOneWidget, reason: 'the proposal text is what he is approving');
    expect(find.text('prefs'), findsOneWidget);
    expect(find.text('Redacted secrets: 2'), findsOneWidget);

    await t.tap(find.text('Save'));
    await t.pumpAndSettle();
    expect(api.calls, [('approveMemory', 'mem_1')], reason: 'allow answers the proposal that was on screen');
    expect(find.byKey(const Key('memory-undo-row')), findsOneWidget, reason: 'a write offers undo');
    expect(find.byKey(const Key('memory-proposal-dock')), findsOneWidget);
    expect(find.text('prefers Arabic replies'), findsNothing);
  });

  testWidgets('a refused undo says so in the host words and keeps the control', (t) async {
    final api = FakeApi()
      ..state['mem_1'] = 'pending'
      ..undoThrows = Exception('undo failed: memory file is read-only');
    final c = MemoryProposalsController(sessionId: 's1', api: api);
    addTearDown(c.dispose);

    c.ingest(MemoryProposalEvent.from(push('memory.proposed'))!);
    await pumpDock(t, c);
    await t.tap(find.text('Save'));
    await t.pumpAndSettle();

    await t.tap(find.text('Undo'));
    await t.pumpAndSettle();
    expect(api.calls.last, ('undoMemory', 'mem_1'));
    expect(find.byKey(const Key('memory-undo-error')), findsOneWidget,
        reason: 'a failed undo must not disappear silently');
    expect(find.textContaining('memory file is read-only'), findsOneWidget,
        reason: 'the host explains the refusal, not the dock');
    expect(find.byKey(const Key('memory-undo-row')), findsOneWidget, reason: 'the control stays to retry');
  });

  testWidgets('a refused approval keeps the proposal and shows the host reason', (t) async {
    final api = FakeApi()
      ..state['mem_1'] = 'written'
      ..approveThrows = Exception('proposal is written');
    final c = MemoryProposalsController(sessionId: 's1', api: api);
    addTearDown(c.dispose);

    c.ingest(MemoryProposalEvent.from(push('memory.proposed'))!);
    await pumpDock(t, c);
    await t.tap(find.text('Save'));
    await t.pumpAndSettle();
    expect(find.byKey(const Key('memory-proposal-error')), findsOneWidget);
    expect(find.textContaining('proposal is written'), findsOneWidget);
    expect(find.text('prefers Arabic replies'), findsOneWidget, reason: 'nothing was written, so it stays');
  });

  test('the dock answers on the session channel with the engine argument shape', () async {
    final seen = <(String, Map<String, Object?>)>[];
    final api = HostMemoryProposalApi((m, p) async {
      seen.add((m, p));
      if (m.endsWith('/pendingMemory')) {
        return [
          {'proposalId': 'mem_1', 'sessionId': 's1', 'topic': 't', 'text': 'x', 'redactions': 0, 'state': 'pending'},
        ];
      }
      return {'proposalId': p['proposalId'], 'sessionId': 's1', 'topic': 't', 'text': 'x', 'redactions': 0, 'state': 'written'};
    });

    await api.pending('s1');
    final w = await api.approve('mem_1');
    await api.reject('mem_2');
    await api.undo('mem_1');

    expect(seen.map((e) => e.$1), [
      'host/zcode-session/pendingMemory',
      'host/zcode-session/approveMemory',
      'host/zcode-session/rejectMemory',
      'host/zcode-session/undoMemory',
    ]);
    expect(seen[1].$2, {'proposalId': 'mem_1'}, reason: 'memory/approve takes {proposalId}');
    expect(seen[0].$2, {'sessionId': 's1'});
    expect(w?.state, 'written');
  });

  testWidgets('the settings sheet lists every pending proposal and answers one', (t) async {
    final seen = <(String, Map<String, Object?>)>[];
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      seen.add((m, p));
      if (m.endsWith('/pendingMemory')) {
        return [
          {'proposalId': 'mem_a', 'sessionId': 's1', 'workspaceKey': '/home/ahmed/work/reev-app', 'topic': 'prefs', 'text': 'prefers Arabic replies', 'redactions': 0, 'state': 'pending'},
          {'proposalId': 'mem_b', 'sessionId': 's2', 'workspaceKey': '/home/ahmed/work/notes-site', 'topic': 'env', 'text': 'uses Debian profile', 'redactions': 1, 'state': 'pending'},
        ];
      }
      return {'proposalId': p['proposalId'], 'sessionId': 's1', 'topic': 't', 'text': 'x', 'redactions': 0, 'state': 'written'};
    }
    await t.pumpWidget(ProviderScope(
      overrides: [hostRpcProvider.overrideWithValue(rpc)],
      child: MaterialApp(
        theme: ReevTheme.zaiDark(),
        locale: const Locale('en'),
        supportedLocales: AppL10n.supportedLocales,
        localizationsDelegates: AppL10n.delegates,
        home: const Scaffold(body: MemoryApprovalsSheet()),
      ),
    ));
    await t.pumpAndSettle();
    expect(find.text('prefers Arabic replies'), findsOneWidget);
    expect(find.text('uses Debian profile'), findsOneWidget);
    // Each row's place, read before the tap: a proposal answers into its own workspace, which
    // is not necessarily the one the sheet was opened from.
    expect(find.text('Writes to reev-app'), findsOneWidget);
    expect(find.text('Writes to notes-site'), findsOneWidget);

    await t.tap(find.descendant(
        of: find.byKey(const ValueKey('memory-approval-mem_b')), matching: find.text('Save')));
    await t.pumpAndSettle();
    expect(seen.where((e) => e.$1.endsWith('/approveMemory')).map((e) => e.$2),
        [{'proposalId': 'mem_b'}], reason: 'the card answers its own proposal');
  });

  test('a memory.updated push turns the proposal into an undoable write', () async {
    final api = FakeApi();
    final c = MemoryProposalsController(sessionId: 's1', api: api);
    addTearDown(c.dispose);
    c.ingest(MemoryProposalEvent.from(push('memory.proposed'))!);
    expect(c.pending, hasLength(1));

    // approval off on the host: the write already happened and arrives as memory.updated
    c.ingest(MemoryProposalEvent.from(push('memory.updated', undoable: true))!);
    expect(c.pending, isEmpty);
    expect(c.written?.proposalId, 'mem_1');
    expect(c.undoError, isNull);
  });

  testWidgets('two workspaces with the same folder name are told apart', (t) async {
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      if (m.endsWith('/pendingMemory')) {
        return [
          {'proposalId': 'mem_a', 'sessionId': 's1', 'workspaceKey': '/home/ahmed/work/reev-app', 'topic': 'prefs', 'text': 'fact a', 'redactions': 0, 'state': 'pending'},
          {'proposalId': 'mem_b', 'sessionId': 's2', 'workspaceKey': '/home/ahmed/personal/reev-app', 'topic': 'prefs', 'text': 'fact b', 'redactions': 0, 'state': 'pending'},
        ];
      }
      return null;
    }
    await t.pumpWidget(ProviderScope(
      overrides: [hostRpcProvider.overrideWithValue(rpc)],
      child: MaterialApp(
        theme: ReevTheme.zaiDark(),
        locale: const Locale('en'),
        supportedLocales: AppL10n.supportedLocales,
        localizationsDelegates: AppL10n.delegates,
        home: const Scaffold(body: MemoryApprovalsSheet()),
      ),
    ));
    await t.pumpAndSettle();
    expect(find.text('Writes to work/reev-app'), findsOneWidget);
    expect(find.text('Writes to personal/reev-app'), findsOneWidget);
  });
}
