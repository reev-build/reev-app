import 'dart:async';

import 'package:flutter/foundation.dart' show debugPrint, visibleForTesting;
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_state/reev_state.dart';

import 'catalog.dart';
import 'network_gate.dart';
import 'port.dart';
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

class ComposerFlow extends AutoDisposeFamilyNotifier<ComposerFlowState, ComposerKey> {
  bool _disposed = false;
  final Set<String> _inflight = {};
  Timer? _retry;

  /// Waits before each automatic re-send after a "not connected" failure
  /// (nothing left the app). After the last one the generic line shows.
  @visibleForTesting
  static List<Duration> retryDelays = const [Duration(seconds: 2), Duration(seconds: 4), Duration(seconds: 8)];

  @override
  ComposerFlowState build(ComposerKey arg) {
    // Uploads are autoDispose; keep them alive as long as the composer is.
    ref.listen(attachmentUploadsProvider(arg.scope), (_, _) {});
    ref.onDispose(() {
      _disposed = true;
      _retry?.cancel();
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

  ComposerSessionView get session {
    if (arg.sessionId == null) return const ComposerSessionView();
    final snap = ref.read(conversationProvider(arg.sessionId!)).snapshot;
    // The pane settles an orphaned turn (a run that died with the previous
    // process); the composer reads the same verdict so Stop and the queue
    // hint do not outlive it.
    return ComposerSessionView.from(snap, settled: ref.read(runSettledProvider)(snap));
  }

  bool get attachmentsReady => !_uploads.anyBusy && uploads.every((a) => a.status == UploadStatus.done);

  bool get hasDraftToSubmit => draft.text.trim().isNotEmpty || uploads.isNotEmpty || draft.mention != null;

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
    int retryAttempt = 0,
  }) async {
    _retry?.cancel();
    if (!canSend) return SubmitResult.notSent;
    // No network: refuse before anything leaves the app. The hub runs on this
    // device, so a send would be ACCEPTED and the turn would only fail later
    // at the provider call, after the text had left the composer. Refusing
    // keeps the draft, shows one line and never spins (submitting stays false).
    if (ref.read(composerNetworkGateProvider).offline) {
      state = state.copyWith(error: 'offline', errorDetail: null);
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
    final wireText = (text ?? submitted.text).trim();
    final refs = [for (final a in uploads) if (a.ref != null) a.ref!];
    final submittedUploadIds = [for (final a in uploads) a.id];
    final commandId = ref.read(composerPortProvider).newCommandId();
    final port = ref.read(composerPortProvider);

    state = state.copyWith(submitting: true, held: null, error: null, errorDetail: null);
    // Old app (video): the typed text stays visible while the send is in
    // flight and clears only when the hub confirms it. Failure paths leave the
    // draft as it is (restore() only re-applies it if it was cleared meanwhile).
    final conv = arg.sessionId == null ? null : ref.read(conversationProvider(arg.sessionId!).notifier);
    conv?.markCommandPending(commandId, 'sendText');

    void restore() {
      if (draft.isEmpty) _draft.update((_) => submitted);
    }

    try {
      final result = await port.sendText(SendTextRequest(
        commandId: commandId,
        sessionId: arg.sessionId,
        text: wireText,
        mention: submitted.mention,
        // Only a model the catalog still has may travel: a stale pick (a
        // removed model, or a saved default from another account) is dropped
        // here rather than sent and refused by the engine.
        modelSelection: wireModelSelection(
            _effectiveSelection,
            ref.read(sessionModelCatalogProvider(arg.sessionId))),
        attachmentRefs: refs,
        delivery: delivery,
        heldDisposition: disposition,
        expectedHeldQueueItemIds: expectedHeldQueueItemIds,
      ));
      switch (result.outcome) {
        case SendOutcome.accepted:
          conv?.expectAcceptedInput(commandId);
          for (final id in submittedUploadIds) {
            _uploads.remove(id);
          }
          // Confirmed: clear unless the user already changed the text.
          if (draft.text == submitted.text) _draft.clear();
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
    }
  }

  Future<SubmitResult> confirmHeld(HeldDisposition d, {String? text}) {
    final h = state.held;
    state = state.copyWith(held: null);
    return submit(delivery: h?.delivery, disposition: d, expectedHeldQueueItemIds: h?.queueItemIds, text: text);
  }

  void dismissHeld() => state = state.copyWith(held: null);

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
