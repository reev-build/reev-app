import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_state/reev_state.dart' as rs;

import '../screens/conversation_screen.dart' show activeComposerBaseProvider;
import 'services.dart';

/// True when a session summary (sessions-index entry) says it is running.
bool summaryRunning(Map<String, dynamic> s) => s['status'] == 'running';

/// True when a conversation snapshot's `rest` shows an active run or a
/// pending interaction: control.phase == "running" (there is no separate
/// started event) or a non-empty pendingInteractions list.
bool snapshotBusy(Map<String, dynamic> rest) {
  final control = rest['control'];
  if (control is Map && control['phase'] == 'running') return true;
  final pending = rest['pendingInteractions'];
  return pending is List && pending.isNotEmpty;
}

/// Pure aggregation over already-collected facts (unit-testable).
bool anyBusy({
  required Iterable<Map<String, dynamic>> summaries,
  required Iterable<Map<String, dynamic>> snapshots,
}) =>
    summaries.any(summaryRunning) || snapshots.any(snapshotBusy);

/// "Any session running or waiting on the user" across every workspace.
/// Sessions-index summaries cover every known session; open conversation
/// snapshots (only those already alive, never created here) add control.phase
/// and pendingInteractions. Feeds the idle-stop rule (30 min with neither).
final appBusyProvider = Provider<bool>((ref) {
  final summaries = <Map<String, dynamic>>[];
  final snapshots = <Map<String, dynamic>>[];
  final keys = <rs.WorkspaceKey>{
    for (final w in ref.watch(workspaceEntriesProvider))
      rs.WorkspaceKey(w.workspacePath,
          identity: w.workspaceIdentity ?? '', authority: w.host),
  };
  final base = ref.watch(activeComposerBaseProvider);
  if (base != null) keys.add(base.workspace);
  for (final k in keys) {
    final idx = ref.watch(rs.sessionsIndexProvider(k));
    for (final e in idx.sessions.entries) {
      summaries.add(e.value);
      final p = rs.conversationProvider(e.key);
      if (ref.exists(p)) {
        snapshots.add(ref.watch(p).snapshot?.rest ?? const {});
      }
    }
  }
  return anyBusy(summaries: summaries, snapshots: snapshots);
});
