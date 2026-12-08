// The dock is mounted by the session screen, in the composer slot, above the composer.
//
// The dock's own tests mount the widget directly, and composer_hit_test proves the composer is
// still tappable with the keyboard up in landscape. Both would stay green if the mount were
// dropped from the screen entirely, which is the failure this file exists to catch: a proposal
// the engine is holding that no screen ever draws.
import 'package:flutter_riverpod/flutter_riverpod.dart' hide Row;
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/screens/active_composer_base.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_app/shell/memory_proposal_dock.dart';
import 'package:reev_app/shell/services.dart' show zcodeSessionApiProvider;
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_state/reev_state.dart';

import 'support/session_harness.dart';

/// A session api whose push stream never fires: this test is about the pending list the screen
/// loads on mount, not about a live push (memory_proposal_dock_test covers the push path).
ZcodeSessionApi _quietApi() => ZcodeSessionApi(ReevWsClient(
      ReevWsConfig(uri: Uri.parse('ws://x/ws'), token: 't', clientId: 'cid'),
      connector: (u, h) async => throw StateError('this test never opens a socket'),
    ));

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('a pending proposal docks above the composer in portrait',
      (t) async {
    final calls = <(String, Map<String, dynamic>)>[];
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      calls.add((m, p));
      if (m.endsWith('/pendingMemory')) {
        return [
          {
            'proposalId': 'mem_a',
            'sessionId': 's1',
            'workspaceKey': '/home/ahmed/work/reev-app',
            'topic': 'prefs',
            'text': 'prefers Arabic replies',
            'redactions': 0,
            'state': 'pending',
          },
        ];
      }
      return null;
    }

    final h = await mountSession(t, overrides: [
      zcodeSessionApiProvider.overrideWithValue(_quietApi()),
      hostRpcProvider.overrideWithValue(rpc),
    ]);
    h.container.read(activeComposerBaseProvider.notifier).state = (
      workspace: const WorkspaceKey('/w'),
      scope: const ComposerScope('mobile', 'host', null),
    );
    await t.pump();
    await t.pump();

    expect(calls.map((c) => c.$1), contains('host/zcode-session/pendingMemory'),
        reason: 'the screen has to ask the host what is pending, not wait for a push');
    expect(find.byType(MemoryProposalDock), findsOneWidget,
        reason: 'a pending proposal has to be drawn by the screen, or the '
            'engine waits for an answer nobody is asked for');
    expect(find.text('prefers Arabic replies'), findsOneWidget);

    // Above the composer, not over it: the card must not cover the field.
    final dock = t.getRect(find.byType(MemoryProposalDock));
    final composer = t.getRect(find.byType(ReevComposerView));
    expect(dock.bottom <= composer.top + 0.5, isTrue,
        reason: 'dock ${dock.bottom} must sit above the composer ${composer.top}');
  });
}
