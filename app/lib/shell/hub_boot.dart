import 'package:reev_state/reev_state.dart';

/// There is no client-side staleness rule any more, and that is the point.
///
/// The old rule compared a turn's `startedAt` against "this process's hub started", where the latter
/// was recorded at APP start (`markEmbeddedHubBootedAt()` with no argument in main.dart). With the
/// foreground service the hub outlives the app, so on relaunch every live turn started before the app
/// came back and the pane settled it: the hub said running, the client overrode it and showed stopped,
/// and a pending permission prompt was nulled while the run still waited on it.
///
/// The rule now: state from a previous process is not live until the server acks, and after the ack the
/// server's `control.phase` is truth with no local override. `ConversationRepository` starts from an
/// empty state and is only filled by the subscribe ack, so "no snapshot" means "no ack yet" - which is
/// why the gate below needs no clock and no persisted state (the repository persists nothing).
///
/// One consequence worth naming: nothing in the pane may render as *settled* before the ack either. A
/// pane that guesses "settled" is a pane that hides a live run, which is the same failure in reverse.
bool conversationAcked(ConversationSnapshot? snapshot) => snapshot != null;

/// `control.phase == "running"` for an acked snapshot. The only input to "is this session working".
bool conversationRunning(ConversationSnapshot? snapshot) {
  if (!conversationAcked(snapshot)) return false;
  final control = snapshot!.rest['control'];
  return control is Map && control['phase'] == 'running';
}

/// The composer's `runSettledProvider` body: settled only once the server has spoken and says the turn
/// is over. Before the ack the composer waits rather than claiming either state.
bool composerRunSettled(ConversationSnapshot? snapshot) {
  if (!conversationAcked(snapshot)) return false;
  return !conversationRunning(snapshot);
}

