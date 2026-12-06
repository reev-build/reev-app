/// One retry for a CAS command that comes back stale.
///
/// A stale `baseRevision` on a live session is not a failure the person can act
/// on: the session moved on between the snapshot they were looking at and the
/// moment their tap landed. The hub tells the client the revision it decided at,
/// so the retry uses that instead of asking the user to try again.
///
/// One retry, never a loop. If the second attempt is stale too, the caller sees
/// it: a command that keeps losing the race is a real problem and hiding it
/// behind silent retries would be the same class of lie as a wrong label.
library;

import 'package:reev_state/reev_state.dart';

/// Send [send] once, and once more with the hub's decision revision when the
/// first answer is `stale`. [baseRevision] is the revision the caller rendered,
/// null when the caller had no snapshot yet: a command without a base cannot be
/// stale, so there is nothing to retry.
Future<CommandAckResult> sendCasOnce({
  required Future<CommandAckResult> Function(int? baseRevision) send,
  required int? baseRevision,
}) async {
  final first = await send(baseRevision);
  if (!first.needsRefresh) return first;
  // No fresher revision to try: retrying the same number would only burn a
  // command id and report the same refusal.
  if (first.revisionAtDecision == baseRevision) return first;
  return send(first.revisionAtDecision);
}
