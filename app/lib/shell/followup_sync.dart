import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_state/reev_state.dart' as rs;

import '../screens/session_screen.dart' show activeSessionIdProvider;
import 'app_state.dart';

/// Original SessionPane effect: the settings page is the source of truth for
/// the interaction behavior; the pane syncs it to the bound session via the
/// CAS setFollowupMode command. Failures are logged-and-dropped there; here
/// they are dropped the same way (a stale CAS simply re-syncs on the next
/// snapshot).
Future<void> pushFollowupMode(WidgetRef ref, {String? sessionId}) async {
  final sid = sessionId ?? ref.read(activeSessionIdProvider);
  final t = ref.read(rs.conversationTransportProvider);
  if (sid == null || t is! rs.ReevWsConversationTransport) return;
  // Let the just-sent input's frame land so the CAS base is current.
  await Future<void>.delayed(const Duration(milliseconds: 400));
  final rev = ref.read(rs.conversationProvider(sid)).snapshot?.revision;
  if (rev == null) return;
  try {
    await t.sendCommand(
      type: 'setFollowupMode',
      sessionId: sid,
      payload: {'mode': ref.read(followupModeProvider)},
      baseRevision: rev,
      commandId: rs.newCommandId(),
    );
  } catch (_) {
    // Stale CAS or unsupported hub: the next snapshot change re-syncs.
  }
}
