import 'package:reev_state/reev_state.dart';

/// There is no client-side staleness rule any more, and that is the point.
///
/// The old rule compared a turn's `startedAt` against "this process's hub started", where the latter
/// was recorded at APP start (`markEmbeddedHubBootedAt()` with no argument in main.dart). The
/// foreground service keeps the hub alive while the app's UI is gone - the activity can be destroyed
/// and rebuilt and the process, with its hub, keeps running - so on relaunch every live turn started
/// before the app came back and the pane settled it: the hub said running, the client overrode it and showed stopped,
/// and a pending permission prompt was nulled while the run still waited on it.
///
/// The rule now: state from a previous process is not live until the server acks, and after the ack the
/// server's `control.phase` is truth with no local override. `ConversationRepository` starts from an
/// empty state and is only filled by the subscribe ack, so "no snapshot" means "no ack yet" - which is
/// why the gate below needs no clock and no persisted state (the repository persists nothing).
///
/// One consequence worth naming: nothing in the pane may render as *settled* before the ack either. A
/// pane that guesses "settled" is a pane that hides a live run, which is the same failure in reverse.
///
/// What survives what, precisely, because "outlives the app" is too loose to build on: the hub
/// outlives the ACTIVITY. A foreground service keeps the process, and so the hub, alive after the
/// activity is destroyed, and a rebuilt UI reattaches through the service's own adoption path
/// (ReevRuntimeService.kt, the endpoint-already-live branch). It does NOT outlive the PROCESS: the
/// service runs in the app's process (the manifest declares no `android:process`), it returns
/// START_NOT_STICKY - "restart only on user action; sticky restarts from background are blocked on
/// API 31+ anyway" - and its onDestroy stops the native hub. A kill takes the hub with it, so a
/// relaunch after one is a cold start, never a reattach.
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

