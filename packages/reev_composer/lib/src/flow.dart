import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_state/reev_state.dart';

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
  const ComposerFlowState({this.submitting = false, this.held, this.error, this.clientAction, this.createdSessionId});
  final bool submitting;
  final HeldConfirmation? held;

  /// Last send failure kind: 'blocked' | 'transport'. Cleared on next submit.
  final String? error;

  /// Delta-39: hub-intercepted UI-owned slash command awaiting app-side
  /// handling ({type, sessionId, ...}). Consumed via [clearClientAction].
  final Map<String, dynamic>? clientAction;

  /// Canonical session id the last accepted send reported (draft promotion
  /// or createSession). Lets the host navigate/adopt the real id.
  final String? createdSessionId;
  ComposerFlowState copyWith({bool? submitting, Object? held = _k, Object? error = _k, Object? clientAction = _k, Object? createdSessionId = _k}) =>
      ComposerFlowState(
          submitting: submitting ?? this.submitting,
          held: identical(held, _k) ? this.held : held as HeldConfirmation?,
          error: identical(error, _k) ? this.error : error as String?,
          clientAction: identical(clientAction, _k) ? this.clientAction : clientAction as Map<String, dynamic>?,
          createdSessionId: identical(createdSessionId, _k) ? this.createdSessionId : createdSessionId as String?);
}

const Object _k = Object();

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

  @override
  ComposerFlowState build(ComposerKey arg) {
    // Uploads are autoDispose; keep them alive as long as the composer is.
    ref.listen(attachmentUploadsProvider(arg.scope), (_, _) {});
    ref.onDispose(() => _disposed = true);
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

  ComposerSessionView get session => arg.sessionId == null
      ? const ComposerSessionView()
      : ComposerSessionView.from(ref.read(conversationProvider(arg.sessionId!)).snapshot);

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

  Future<SubmitResult> submit({
    Delivery? delivery,
    HeldDisposition? disposition,
    List<String>? expectedHeldQueueItemIds,
    String? text,
  }) async {
    if (!canSend) return SubmitResult.notSent;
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

    state = state.copyWith(submitting: true, held: null, error: null);
    // Optimistic input: clear first, restore on failure.
    _draft.clear();
    final cleared = draft; // revision marker: unchanged object while user is idle
    final conv = arg.sessionId == null ? null : ref.read(conversationProvider(arg.sessionId!).notifier);
    conv?.markCommandPending(commandId, 'sendText');

    void restore() {
      if (identical(draft, cleared) || draft.isEmpty) _draft.update((_) => submitted);
    }

    try {
      final result = await port.sendText(SendTextRequest(
        commandId: commandId,
        sessionId: arg.sessionId,
        text: wireText,
        mention: submitted.mention,
        modelSelection: submitted.modelSelection,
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
      // ACK): do NOT replay. Settle the overlay, restore the text, and let
      // snapshot recovery decide (acceptedInput watchdog is not armed).
      conv?.settleCommand(commandId);
      restore();
      state = state.copyWith(submitting: false, error: 'transport');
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
      if (!_disposed && uploads.any((u) => u.id == id)) _uploads.fail(id, big ? 'tooLarge' : 'upload');
    } finally {
      _inflight.remove(id);
    }
  }
}
