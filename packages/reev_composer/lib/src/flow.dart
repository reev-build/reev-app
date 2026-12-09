import 'dart:async';

import 'package:flutter/foundation.dart' show debugPrint, visibleForTesting;
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart' show ImageProvider;
import 'package:reev_state/reev_state.dart';

import 'catalog.dart';
import 'network_gate.dart';
import 'port.dart';
import 'quotes.dart';
import 'session_view.dart';

/// Identity of one composer instance. [sessionId] null = draft task
/// (first message creates the session; routing is not gated on a snapshot).
class ComposerKey {
  const ComposerKey(this.workspace, this.scope, this.sessionId);
  final WorkspaceKey workspace;
  final ComposerScope scope;
  final String? sessionId;
  bool get draftMode => sessionId == null;
  @override
  bool operator ==(Object other) =>
      other is ComposerKey &&
      other.workspace == workspace &&
      other.scope == scope &&
      other.sessionId == sessionId;
  @override
  int get hashCode => Object.hash(workspace, scope, sessionId);
}

/// The scope a session's prompt history is kept under. The reference keys it to
/// the session (promptHistoryStorage.ts @82a618d4); a draft has no session id
/// yet, so its workspace and composer scope stand in until the hub promotes it.
String promptHistoryScope(ComposerKey key) {
  final s = key.sessionId;
  if (s != null) return s;
  return 'draft:${key.workspace.path}:${key.scope.key}';
}

class HeldConfirmation {
  const HeldConfirmation(this.queueItemIds, this.delivery);
  final List<String> queueItemIds;
  final Delivery? delivery;
}

class ComposerFlowState {
  const ComposerFlowState({this.submitting = false, this.held, this.error, this.errorDetail, this.clientAction, this.createdSessionId});
  final bool submitting;
  final HeldConfirmation? held;

  /// Last send failure kind: 'blocked' | 'connection' | 'noWorkspace' |
  /// 'transport'. Cleared on next submit.
  final String? error;

  /// Short raw technical reason for 'transport' (shown in parentheses).
  final String? errorDetail;

  /// Delta-39: hub-intercepted UI-owned slash command awaiting app-side
  /// handling ({type, sessionId, ...}). Consumed via [clearClientAction].
  final Map<String, dynamic>? clientAction;

  /// Canonical session id the last accepted send reported (draft promotion
  /// or createSession). Lets the host navigate/adopt the real id.
  final String? createdSessionId;
  ComposerFlowState copyWith({bool? submitting, Object? held = _k, Object? error = _k, Object? errorDetail = _k, Object? clientAction = _k, Object? createdSessionId = _k}) =>
      ComposerFlowState(
          submitting: submitting ?? this.submitting,
          held: identical(held, _k) ? this.held : held as HeldConfirmation?,
          error: identical(error, _k) ? this.error : error as String?,
          errorDetail: identical(errorDetail, _k) ? this.errorDetail : errorDetail as String?,
          clientAction: identical(clientAction, _k) ? this.clientAction : clientAction as Map<String, dynamic>?,
          createdSessionId: identical(createdSessionId, _k) ? this.createdSessionId : createdSessionId as String?);
}

const Object _k = Object();

/// How a thrown send error is shown. 'connection' = socket/runtime down;
/// [notSent] means the transport proved nothing left the app (safe to retry).
class SendFailure {
  const SendFailure(this.kind, this.detail, {this.notSent = false});
  final String kind;
  final String detail;
  final bool notSent;
}

const _detailMax = 80;

SendFailure classifySendError(Object e) {
  var detail = e is TransportError ? '${e.kind.name}: ${e.message}' : '$e';
  detail = detail.replaceAll(RegExp(r'\s+'), ' ').trim();
  if (detail.length > _detailMax) detail = '${detail.substring(0, _detailMax - 1)}…';
  if (e is ArgumentError && '${e.message}'.contains('workspaceId')) {
    return SendFailure('noWorkspace', detail);
  }
  if (e is TransportError &&
      (e.kind == TransportErrorKind.runtimeRecycled || e.kind == TransportErrorKind.runtimeUnavailable)) {
    return SendFailure('connection', detail, notSent: e.message.contains('not connected') || e.message.contains('connect failed'));
  }
  if (e is TimeoutException) return SendFailure('connection', detail);
  return SendFailure('transport', detail);
}

enum SubmitResult { sent, notSent, needsConfirmation, failed }

/// Send / stop / attachment orchestration for one composer.
///
/// Send contract (mirrors ConversationComposer.tsx `submit`):
/// 1. canSend = !submitting && has content && routing allows && attachments ready.
/// 2. Draft is claimed and cleared immediately (optimistic input) and the
///    command is registered as pending in the conversation overlay.
/// 3. accepted -> expect the accepted-input projection, clear attachments.
///    blocked / confirmationRequired / transport error -> settle the pending
///    command and restore the draft ONLY if the user has not typed since.
/// 4. routing `choice` (held queue) never reaches the server without a
///    disposition: the user is asked first (clear / keep).
/// 5. Stop shows only when canStop and there is nothing to submit.
final composerFlowProvider = NotifierProvider.autoDispose
    .family<ComposerFlow, ComposerFlowState, ComposerKey>(ComposerFlow.new);

/// Visible slash commands the App layer consumes itself, and therefore the
/// ones it refuses to consume while the draft carries attachments: the
/// reference's parse returns null before it recognises any command
/// (packages/shared/src/zcode-protocol-v4/submission.ts:38 @82a618d4,
/// `parseV4VisibleSlashCommand` at :29), so /compact and /goal alike.
///
/// The full parse lives in reev_session_pane/lib/src/logic/slash_commands.dart
/// and is reached from nowhere yet; this is the name test only, because the
/// refusal has to run where the draft and its uploads are read.
final _visibleSlashCommand =
    RegExp(r'^\/(compact|compress|goal|target)(?:\s|$)', caseSensitive: false);

/// The line a refused command shows, or null when nothing is refused.
///
/// The reference is silent here: the content is not consumed and goes to the
/// model as ordinary text. We refuse and say why instead, because either
/// outcome leaves the user unable to tell what happened - a compact they did
/// not ask for, or a command the model reads as prose.
String? visibleSlashCommandRefusal(
  String text, {
  required int attachments,
  required int contextAttachments,
}) {
  if (attachments <= 0 && contextAttachments <= 0) return null;
  final m = _visibleSlashCommand.firstMatch(text.trim());
  if (m == null) return null;
  final name = m.group(1)!.toLowerCase();
  final what = attachments > 0
      ? (attachments == 1 ? 'an attachment' : '$attachments attachments')
      : (contextAttachments == 1
          ? 'a context attachment'
          : '$contextAttachments context attachments');
  return '/$name does not run with $what attached. Remove it and send again.';
}

class ComposerFlow extends AutoDisposeFamilyNotifier<ComposerFlowState, ComposerKey> {
  bool _disposed = false;
  final Set<String> _inflight = {};
  Timer? _retry;

  /// The send's last-resort bound, owned here rather than by Future.timeout.
  ///
  /// A timeout on a future that never completes keeps its timer alive after the
  /// flow is gone, and the app suite catches exactly that: "A Timer is still
  /// pending even after the widget tree was disposed" (home_shot_test 360x800
  /// sending). Owning the timer means the settle path and the dispose path both
  /// cancel it.
  Timer? _sendBound;

  /// Bounds armed right now, across every composer. Test-only, so a test can
  /// assert that a flow disposed mid-send left none behind - the app suite's
  /// pending-timer check catches the symptom, this names the cause.
  @visibleForTesting
  static int liveBounds = 0;

  void _armBound(Completer<void> bound) {
    _cancelBound();
    liveBounds++;
    _sendBound = Timer(ackTimeout, () {
      // Fired: the timer is spent, so it is no longer one of the armed bounds.
      _sendBound = null;
      liveBounds--;
      if (!bound.isCompleted) bound.complete();
    });
  }

  void _cancelBound() {
    final b = _sendBound;
    if (b == null) return;
    b.cancel();
    _sendBound = null;
    liveBounds--;
  }

  /// Waits before each automatic re-send after a "not connected" failure
  /// (nothing left the app). After the last one the generic line shows.
  @visibleForTesting
  static List<Duration> retryDelays = const [Duration(seconds: 2), Duration(seconds: 4), Duration(seconds: 8)];

  /// The last-resort bound on one send: after this, the composer takes itself
  /// back even though nothing answered.
  ///
  /// It is not the normal exit. A send settles on whichever lands first, the
  /// hub's ACK or the accepted-input projection, so a hub that is retrying the
  /// provider (released build 0870a882: "Retrying 6 of 10 - HTTP 503") and
  /// never answers still resolves the moment the row appears. This only covers
  /// the case where neither ever comes, where `submitting` - which gates
  /// [canSend] - would otherwise leave the send button spinning for the life of
  /// the screen while the transcript kept streaming.
  @visibleForTesting
  static Duration ackTimeout = const Duration(seconds: 30);

  @override
  ComposerFlowState build(ComposerKey arg) {
    // Uploads are autoDispose; keep them alive as long as the composer is.
    ref.listen(attachmentUploadsProvider(arg.scope), (_, _) {});
    ref.onDispose(() {
      _disposed = true;
      _retry?.cancel();
      _cancelBound();
    });
    // Attachments picked before the session existed (original: `waitingSession`)
    // or orphaned by a previous instance start as soon as a session id exists.
    if (arg.sessionId != null) {
      Future.microtask(drainWaiting);
      // Keep the conversation subscription alive so the prewarmed draft
      // session's snapshot (routing gate) actually arrives.
      ref.listen(conversationProvider(arg.sessionId!), (_, _) {});
    }
    return const ComposerFlowState();
  }

  ComposerDraftNotifier get _draft => ref.read(composerDraftProvider(arg.scope).notifier);
  ComposerDraft get draft => ref.read(composerDraftProvider(arg.scope));
  AttachmentUploadsNotifier get _uploads => ref.read(attachmentUploadsProvider(arg.scope).notifier);
  List<AttachmentUpload> get uploads => ref.read(attachmentUploadsProvider(arg.scope));

  /// Passages quoted into this draft. Read where the draft is read, so the
  /// chips and the send cannot disagree about what is attached.
  List<ComposerQuote> get quotes => ref.read(composerQuotesProvider(arg));

  void addQuote(ComposerQuote quote) =>
      ref.read(composerQuotesProvider(arg).notifier).add(quote);

  void removeQuote(String id) =>
      ref.read(composerQuotesProvider(arg).notifier).remove(id);

  ComposerSessionView get session {
    if (arg.sessionId == null) return const ComposerSessionView();
    final snap = ref.read(conversationProvider(arg.sessionId!)).snapshot;
    // The pane settles an orphaned turn (a run that died with the previous
    // process); the composer reads the same verdict so Stop and the queue
    // hint do not outlive it.
    return ComposerSessionView.from(snap, settled: ref.read(runSettledProvider)(snap));
  }

  bool get attachmentsReady => !_uploads.anyBusy && uploads.every((a) => a.status == UploadStatus.done);

  bool get hasDraftToSubmit =>
      draft.text.trim().isNotEmpty ||
      uploads.isNotEmpty ||
      quotes.isNotEmpty ||
      draft.mention != null;

  bool get canSend =>
      !state.submitting &&
      hasDraftToSubmit &&
      // A session id with no snapshot yet (prewarmed draft) has no routing
      // info: treat it as draft-mode so the first send dispatches.
      session.routingAllowsSend(draftMode: arg.draftMode || !session.hasSnapshot) &&
      attachmentsReady;

  /// Stop replaces send only with an empty draft.
  bool get showStop => session.canStop && !hasDraftToSubmit;

  /// The selection this composer would submit: the draft's own pick, else the
  /// session's saved model resolved against the live catalog. The draft is
  /// only written when the user picks, so reading it alone let a levelled
  /// model send with no level and skip the refusal (device 707e384).
  Map<String, dynamic>? get _effectiveSelection {
    final d = draft.modelSelection;
    if (d != null) return d;
    final sid = arg.sessionId;
    if (sid == null) return null;
    final catalog = ref.read(sessionModelCatalogProvider(sid));
    final settings = ref.read(conversationProvider(sid)).snapshot?.rest['settings'];
    final sel = resolveSelection(
        catalog, currentSelectionFromSettings(settings, catalog));
    if (sel == null) return null;
    return {
      'providerId': sel.providerId,
      'modelId': sel.modelId,
      if (sel.thoughtIndex != null) 'thought': sel.thoughtIndex,
    };
  }

  Future<SubmitResult> submit({
    Delivery? delivery,
    HeldDisposition? disposition,
    List<String>? expectedHeldQueueItemIds,
    String? text,
    // Row 30: a command the composer sends on the user's behalf (the context
    // popup's compression action). It travels the same port and ACK path as a
    // typed message, but it is not the draft: the draft is neither sent nor
    // cleared, so a half-written message survives the compression.
    String? commandText,
    // Structured context the view holds as chips. They are serialized into
    // [text] before it gets here, so their number cannot be recovered from it;
    // the view is the only place that knows. Null means "the view did not say",
    // and then the draft's own mention is the only context this class can see.
    int? contextAttachmentCount,
    int retryAttempt = 0,
    // Rows 28/29: the session's highspeed card, when the host has one. The
    // draw is awaited inside the send, as the reference waits inside its own.
    HighspeedCardController? highspeed,
  }) async {
    _retry?.cancel();
    if (!canSend && commandText == null) return SubmitResult.notSent;
    // No network: refuse before anything leaves the app. The hub runs on this
    // device, so a send would be ACCEPTED and the turn would only fail later
    // at the provider call, after the text had left the composer. Refusing
    // keeps the draft, shows one line and never spins (submitting stays false).
    if (ref.read(composerNetworkGateProvider).offline) {
      state = state.copyWith(error: 'offline', errorDetail: null);
      return SubmitResult.notSent;
    }
    // Read at submit time, not from a copy taken earlier: a user who attaches
    // and sends quickly is exactly the case this gate exists for.
    final slashRefusal = commandText != null
        ? null
        : visibleSlashCommandRefusal(
      text ?? draft.text,
      attachments: uploads.length,
      contextAttachments:
          contextAttachmentCount ?? (draft.mention == null ? 0 : 1),
    );
    if (slashRefusal != null) {
      // A notice in the transcript, not a send error: nothing failed, the send
      // did not happen. The app already routes a commandResponse client action
      // into the session's own notice line.
      state = state.copyWith(
          clientAction: {'type': 'commandResponse', 'text': slashRefusal});
      return SubmitResult.notSent;
    }
    // Reference createComposerSubmissionConfig: a selection the model cannot
    // run (reasoning level empty or not one of its values) is not submitted.
    // The composer shows the standing "choose a thinking level" line instead
    // of sending and letting the engine refuse it.
    final issue = modelSelectionIssue(
        ref.read(sessionModelCatalogProvider(arg.sessionId)),
        _effectiveSelection);
    if (issue != null) {
      state = state.copyWith(error: issue, errorDetail: null);
      return SubmitResult.notSent;
    }
    final view = session;
    if (view.routingMode == 'choice' && disposition == null) {
      state = state.copyWith(held: HeldConfirmation(view.queueItemIds, delivery), error: null);
      return SubmitResult.needsConfirmation;
    }
    final submitted = draft;
    // Freeze the composer's intent here, at submit (reference
    // createComposerSubmissionConfig, composerSubmissionConfig.ts:22 @82a618d4: "freeze
    // the intent now, copy every leaf, so a switch during the await cannot
    // change this request"). The mode comes from the DRAFT, never from the
    // session: a draft with no revision yet cannot commit a mode switch
    // (setMode CASes on it), so reading the session's mode here is what made a
    // pick made before the first send die with the composer.
    //
    // Plan is the reference's orthogonal flag, not a mode of its own: it sends
    // mode "build" plus planEnabled true (:38-39). A flag the user never set is
    // left off the request rather than sent as false, so the session's own
    // value survives.
    final wireMode = submitted.mode == 'plan' ? 'build' : submitted.mode;
    final wirePlan =
        submitted.mode == 'plan' ? true : submitted.planEnabled;
    final wireText = (commandText ?? text ?? submitted.text).trim();
    // What the engine receives: the visible draft plus the quoted passages.
    // `wireText` stays the visible text - it is what prompt history records and
    // what "did the user edit since" compares against.
    final outboundText = composerPromptText(wireText, quotes);
    final refs = [for (final a in uploads) if (a.ref != null) a.ref!];
    final submittedUploadIds = [for (final a in uploads) a.id];
    final commandId = ref.read(composerPortProvider).newCommandId();
    final port = ref.read(composerPortProvider);
    // The reference keeps the last prompts per session in prefs
    // (promptHistoryStorage.ts @82a618d4), so Up still recalls them after a
    // restart; the field's own memory alone dies with the composer. A
    // compression command is not a prompt the user typed (row 30), so it is
    // not recorded here.
    if (commandText == null && wireText.isNotEmpty) {
      ref.read(promptHistoryProvider).push(promptHistoryScope(arg), wireText);
    }

    state = state.copyWith(submitting: true, held: null, error: null, errorDetail: null);
    // Old app (video): the typed text stays visible while the send is in
    // flight and clears only when the hub confirms it. Failure paths leave the
    // draft as it is (restore() only re-applies it if it was cleared meanwhile).
    final conv = arg.sessionId == null ? null : ref.read(conversationProvider(arg.sessionId!).notifier);
    conv?.markCommandPending(commandId, 'sendText');

    void restore() {
      if (commandText == null && draft.isEmpty) _draft.update((_) => submitted);
    }

    // The reference settles a send from the accepted-input projection, not from
    // the ACK alone: a lost ACK is not a lost message, and the hub can be
    // inside a provider retry loop (Ahmed, released 0870a882: "Retrying 6 of
    // 10 - HTTP 503") long enough that the ACK never comes at all
    // (ConversationComposer.tsx:1930-1950 @82a618d4 - sent or ACK lost, both settle on
    // the authority projection). So the send completes on whichever lands
    // first, the ACK or the row in the transcript. The bound below is the last
    // resort that gives the button back, because `submitting` gates canSend.
    // The highspeed draw, before the turn is handed off: the reference waits
    // inside its send, on its own budget (HIGHSPEED_SEND_WAIT_BUDGET_MS,
    // highspeedSend.ts:104 @ REEV archive 2026-12-01, copy c7735821). A fallback
    // is not a failed send - the turn goes out on the session's own selection -
    // and a throw is caught here so a card problem can never cost the user
    // their message. The draft is untouched either way.
    var wireSel = wireModelSelection(
        _effectiveSelection, ref.read(sessionModelCatalogProvider(arg.sessionId)));
    Map<String, dynamic>? wireExecution;
    if (highspeed != null && arg.sessionId != null && commandText == null) {
      final sel = wireSel;
      if (sel != null) {
        try {
          final outcome = await highspeed.prepareForSend(
            taskId: arg.sessionId!,
            providerId: '${sel['providerId']}',
            model: '${sel['modelId']}',
            reasoningLevel:
                (sel['options'] as Map?)?['reasoningLevel'] as String?,
          );
          final ex = outcome.accelerated ? outcome.execution : null;
          final executionSelection = ex?['modelSelection'];
          final execution = ex?['modelExecution'];
          // Both or neither: the copy returns no override at all when an
          // accelerated answer carries no execution material
          // (highspeedSend.ts:63-85, early returns :70 and :75 @ REEV archive
          // 2026-12-01, copy c7735821), so the mock draw keeps its card
          // and the turn runs on the session's own selection. An execution with
          // no credentials would claim an accelerated turn the engine cannot run.
          if (executionSelection is Map && execution is Map) {
            wireSel = executionSelection.cast<String, dynamic>();
            wireExecution = execution.cast<String, dynamic>();
          }
        } catch (e) {
          debugPrint('[reev.composer] highspeed prepare failed: $e');
        }
      }
    }

    final baseline = _lastRealUserRowId(arg.sessionId);
    final accepted = Completer<void>();
    void settle() {
      if (accepted.isCompleted) return;
      if (_projectionHasOurRow(arg.sessionId, commandId, outboundText, baseline)) {
        accepted.complete();
      }
    }

    final sub = arg.sessionId == null
        ? null
        : ref.listen(conversationProvider(arg.sessionId!), (_, _) => settle());
    // The bound this send runs under, as a timer this flow owns: it fires only
    // when neither the ACK nor the row arrives, and it is cancelled the moment
    // the send settles or the composer goes away.
    final bound = Completer<void>();
    _armBound(bound);
    try {
      final ack = port.sendText(SendTextRequest(
        commandId: commandId,
        sessionId: arg.sessionId,
        text: outboundText,
        mention: submitted.mention,
        // Only a model the catalog still has may travel: a stale pick (a
        // removed model, or a saved default from another account) is dropped
        // here rather than sent and refused by the engine.
        modelSelection: wireSel,
        modelExecution: wireExecution,
        mode: wireMode,
        planEnabled: wirePlan,
        attachmentRefs: refs,
        delivery: delivery,
        heldDisposition: disposition,
        expectedHeldQueueItemIds: expectedHeldQueueItemIds,
      ));
      settle(); // the row can already be in the snapshot the ACK has not reached
      final result = await Future.any<SendResult>([
        ack,
        accepted.future.then((_) => const SendResult(SendOutcome.accepted)),
        bound.future.then<SendResult>(
            (_) => throw TimeoutException('send not answered', ackTimeout)),
      ]);
      switch (result.outcome) {
        case SendOutcome.accepted:
          conv?.expectAcceptedInput(commandId);
          for (final id in submittedUploadIds) {
            _uploads.remove(id);
          }
          // The quoted passages were consumed by this send; a quote left behind
          // would ride the next message too.
          ref.read(composerQuotesProvider(arg).notifier).clear();
          // Confirmed: clear unless the user already changed the text.
          if (commandText == null && draft.text == submitted.text) _draft.clear();
          _draft.flush();
          // Draft promotion (emulator a4238f1): the hub can answer a send on
          // a prewarmed draft id with its canonical session id. Alias
          // draft -> real so stop/mailbox/followup resolve to the real one.
          final realSid = result.sessionId;
          final argSid = arg.sessionId;
          if (realSid != null && argSid != null && realSid != argSid) {
            ref.read(sessionIdAliasesProvider.notifier).state = {
              ...ref.read(sessionIdAliasesProvider),
              argSid: realSid,
            };
          }
          state = state.copyWith(submitting: false, clientAction: result.clientAction, createdSessionId: realSid);
          return SubmitResult.sent;
        case SendOutcome.blocked:
          conv?.settleCommand(commandId);
          restore();
          state = state.copyWith(submitting: false, error: 'blocked');
          return SubmitResult.failed;
        case SendOutcome.confirmationRequired:
          conv?.settleCommand(commandId);
          restore();
          final latest = session.queueItemIds;
          state = state.copyWith(
              submitting: false,
              held: HeldConfirmation(latest.isNotEmpty ? latest : view.queueItemIds, delivery));
          return SubmitResult.needsConfirmation;
      }
    } on TimeoutException {
      // Neither answered inside the bound. The text comes back only when the
      // transcript still has no row for it: a send the authority accepted is
      // never put back in the draft, or the user sends it twice.
      if (_projectionHasOurRow(arg.sessionId, commandId, outboundText, baseline)) {
        conv?.settleCommand(commandId);
        if (draft.text == submitted.text) _draft.clear();
        _draft.flush();
        return SubmitResult.sent;
      }
      conv?.settleCommand(commandId);
      restore();
      debugPrint('[reev.composer] send: no ACK and no row after '
          '${ackTimeout.inSeconds}s');
      state = state.copyWith(error: 'connection', errorDetail: null);
      return SubmitResult.failed;
    } catch (e) {
      // A transport failure is not proof the server never admitted it (lost
      // ACK): do NOT replay, except when the transport proves nothing was
      // sent ("not connected"): then one bounded auto-retry once it is back.
      // Settle the overlay and restore the text either way.
      conv?.settleCommand(commandId);
      restore();
      final f = classifySendError(e);
      debugPrint('[reev.composer] send failed kind=${f.kind} notSent=${f.notSent} attempt=$retryAttempt: $e');
      final canRetry = f.notSent && retryAttempt < retryDelays.length;
      state = state.copyWith(
          submitting: false,
          error: f.kind == 'connection' && !canRetry && f.notSent ? 'transport' : f.kind,
          errorDetail: f.detail);
      if (canRetry) {
        _retry = Timer(retryDelays[retryAttempt], () {
          if (_disposed || state.submitting || state.error != 'connection') return;
          // Only while the restored draft is what we sent (user did not edit).
          if (draft.text.trim() != submitted.text.trim()) return;
          unawaited(submit(
              delivery: delivery,
              disposition: disposition,
              expectedHeldQueueItemIds: expectedHeldQueueItemIds,
              text: text,
              retryAttempt: retryAttempt + 1));
        });
      }
      return SubmitResult.failed;
    } finally {
      _cancelBound();
      sub?.close();
      // Whatever branch ran, the composer gets its button back: submitting
      // gates canSend, and a send that returned none of the outcomes above
      // used to leave it spinning for the life of the screen.
      if (state.submitting) state = state.copyWith(submitting: false);
    }
  }

  /// The newest `realUser` userInput row id in the session, or null.
  ///
  /// This is only the baseline for the text fallback. The primary proof that a
  /// row is ours is its command id: the bridge stamps the admitted v4
  /// commandId onto the userInput row as `sourceCommandId`
  /// (backend/crates/reev-protocol/src/v4_bridge.rs:118-121, written at :469),
  /// and [_projectionHasOurRow] checks it first. The text-plus-recency rule is
  /// for a row that carries no id at all - an older engine, or a row the engine
  /// stamped itself - where the id cannot be there to read.
  int? _lastRealUserRowId(String? sid) {
    if (sid == null) return null;
    final snap = ref.read(conversationProvider(sid)).snapshot;
    if (snap == null) return null;
    int? newest;
    for (final r in snap.rows.window) {
      if (r['kind'] != 'userInput' || r['origin'] != 'realUser') continue;
      final id = r['rowId'];
      if (id is int && (newest == null || id > newest)) newest = id;
    }
    return newest;
  }

  /// Does the transcript already carry the row this send produced? Three
  /// shapes, in the order the engine can produce them: our command id on a
  /// queue item (queued behind a running turn), our command id on the row, or a
  /// row the engine stamped itself - the same text, newer than the session's
  /// newest user row when the send left.
  bool _projectionHasOurRow(
      String? sid, String commandId, String text, int? baseline) {
    if (sid == null) return false;
    final snap = ref.read(conversationProvider(sid)).snapshot;
    if (snap == null) return false;
    if (snap.queueItems.any((i) => i['sourceCommandId'] == commandId)) return true;
    for (final r in snap.rows.window) {
      if (r['kind'] != 'userInput' || r['origin'] != 'realUser') continue;
      if (r['sourceCommandId'] == commandId) return true;
      final id = r['rowId'];
      if (id is int &&
          (baseline == null || id > baseline) &&
          (r['text'] as String?)?.trim() == text.trim()) {
        return true;
      }
    }
    return false;
  }

  Future<SubmitResult> confirmHeld(HeldDisposition d, {String? text}) {
    final h = state.held;
    state = state.copyWith(held: null);
    return submit(delivery: h?.delivery, disposition: d, expectedHeldQueueItemIds: h?.queueItemIds, text: text);
  }

  void dismissHeld() => state = state.copyWith(held: null);

  /// Row 16: the user can close a failure banner
  /// (ChatErrorBanner.tsx:435-444 @82a618d4, chat.error.dismiss). The draft is
  /// already restored by the failure path, so this only clears the line.
  void dismissError() => state = state.copyWith(error: null, errorDetail: null);

  /// The app consumed a delta-39 clientAction (navigation done).
  void clearClientAction() => state = state.copyWith(clientAction: null);

  Future<void> stop() async {
    final id = arg.sessionId;
    if (id == null || !showStop) return;
    await ref.read(composerPortProvider).stop(id);
  }

  /// Adds a picked attachment. With a session it uploads now; in a draft task
  /// (no session yet) it WAITS, like the original's `waitingSession` state:
  /// the draft session is created by the app (prewarm) and the upload starts
  /// when the composer is rebuilt with that session id. Send stays disabled
  /// until every attachment is uploaded.
  Future<void> addAttachment(String id, String name) async {
    _uploads.add(AttachmentUpload(id, name));
    if (arg.sessionId == null) return;
    await _run(id, name);
  }

  /// Uploads everything still queued (or orphaned mid-upload).
  Future<void> drainWaiting() async {
    if (_disposed || arg.sessionId == null) return;
    final todo = [
      for (final u in uploads)
        if ((u.status == UploadStatus.queued || u.status == UploadStatus.uploading) && !_inflight.contains(u.id)) u
    ];
    await Future.wait([for (final u in todo) _run(u.id, u.name)]);
  }

  Future<void> retryAttachment(String id) async {
    final a = uploads.where((u) => u.id == id).firstOrNull;
    if (a == null) return;
    _uploads.retry(id);
    if (arg.sessionId == null) return;
    await _run(id, a.name);
  }

  void removeAttachment(String id) => _uploads.remove(id);

  /// A local thumbnail for a pending attachment, when the app can supply one
  /// ([ComposerAttachmentPreview]). Null leaves the chip's type icon.
  ImageProvider? previewFor(String id) {
    final port = ref.read(composerPortProvider);
    // ComposerAttachmentPreview is an optional capability, not a supertype of
    // ComposerPort, so the check needs the explicit cast.
    if (port is ComposerAttachmentPreview) {
      return (port as ComposerAttachmentPreview).attachmentPreview(id);
    }
    return null;
  }

  Future<void> _run(String id, String name) async {
    if (!_inflight.add(id)) return;
    final port = ref.read(composerPortProvider);
    try {
      final r = await port.uploadAttachment(id, name, (p) {
        if (!_disposed && uploads.any((u) => u.id == id)) _uploads.progress(id, p);
      });
      if (!_disposed && uploads.any((u) => u.id == id)) _uploads.done(id, r);
    } catch (e) {
      final big = e is TransportError && e.message.contains('attachment.tooLarge');
      if (!_disposed && uploads.any((u) => u.id == id)) {
        // The host's reason travels with the failure so the chip can say what
        // went wrong instead of a bare "failed" (reference uploadError).
        _uploads.fail(id, big ? 'tooLarge' : 'upload',
            error: e is TransportError ? e.message : '$e');
      }
    } finally {
      _inflight.remove(id);
    }
  }
}
