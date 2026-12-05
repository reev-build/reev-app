import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_state/reev_state.dart';

/// Wall-clock instant this process's embedded hub started, or null when the
/// app talks to a hub it did not start (desktop CLI, tests). The session pane
/// uses it to tell a live turn from one that died with the previous process:
/// the engine restores an orphaned turn with `control.canStop` still true.
final hubBootedAtProvider = Provider<DateTime?>((ref) => embeddedHubBootedAt);

/// Set by main() when the embedded hub reports ready. Kept as a plain global
/// because the hub starts before any ProviderScope exists.
DateTime? embeddedHubBootedAt;

/// Record the boot instant; called from the hub start paths in main().
void markEmbeddedHubBootedAt([DateTime? at]) {
  embeddedHubBootedAt = at ?? DateTime.now();
}

/// Start of the conversation's first active work, from `control.activeWorks`.
int? firstActiveWorkStartMs(Object? control) {
  if (control is! Map) return null;
  final w = control['activeWorks'];
  if (w is! List || w.isEmpty || w.first is! Map) return null;
  final v = (w.first as Map)['startedAt'];
  return v is num ? v.toInt() : null;
}

/// A turn that started before this process's hub cannot still be running.
/// Shared by the session pane (which settles the orphaned turn) and the
/// composer (which must then read idle instead of showing Stop and the
/// follow-up queue hint).
bool runIsStale({
  required bool rawCanStop,
  required int? workStartMs,
  required DateTime? hubBootedAt,
}) =>
    rawCanStop &&
    hubBootedAt != null &&
    workStartMs != null &&
    workStartMs < hubBootedAt.millisecondsSinceEpoch;

/// The composer's `runSettledProvider` body: same rule, read off a snapshot.
bool composerRunSettled(ConversationSnapshot? snapshot, DateTime? hubBootedAt) {
  final control = snapshot?.rest['control'];
  return runIsStale(
    rawCanStop: control is Map && control['canStop'] == true,
    workStartMs: firstActiveWorkStartMs(control),
    hubBootedAt: hubBootedAt,
  );
}
