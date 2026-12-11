/// Whether "Reset chat + files" may be offered on a user message, and why not.
///
/// Ported from the reference's `editWorkspaceRewindAvailability`
/// (v4/ConversationTurnGroup.tsx:1460-1469): the reason is computed in one place,
/// in that precedence order, and the row only renders it. The tooltip's
/// description is the reason in the catalog's own words
/// (v4/ConversationRowView.tsx:989-994), and the four reason strings are the four
/// `chat.edit.resetConversationAndFiles.*` entries the catalog already carries.
///
/// The turn header now carries the field the reference gates on:
/// `actions.canRewindFiles`, written by reev-protocol/src/v4_bridge.rs only when the
/// turn's fileChanges are still applied and the host's snapshot store opened. It is the
/// only source for the gate - there is no second probe that could disagree with it - and
/// it is read with `== true`, so an absent field (the normal state for a turn that changed
/// nothing) draws nothing rather than a disabled control.
library;

import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_state/reev_state.dart';

/// Why the rewind entry is not offered, when it is offered at all.
///
/// There is deliberately no "unavailable" reason: the turn header's `actions.canRewindFiles`
/// is absent both for a turn that changed nothing and for a host whose snapshot store never
/// opened, and the gate draws nothing in either case rather than a disabled control with a
/// reason. The sentence for the second case is the refusal toast's, where the host's own
/// code (`fault.command.blocked.fileRewindUnavailable`) says which one happened.
enum FileRewindReason { available, noFiles, reverted, running }

class FileRewindAvailability {
  const FileRewindAvailability(this.reason);

  final FileRewindReason reason;

  bool get enabled => reason == FileRewindReason.available;

  /// The tooltip's second line: the reason, or null when there is nothing to
  /// explain (the reference passes `undefined` for `available`).
  String? description(ReevL10n r) => switch (reason) {
        FileRewindReason.available => null,
        FileRewindReason.noFiles => r.chatEditResetConversationAndFilesNoFiles,
        FileRewindReason.reverted => r.chatEditResetConversationAndFilesReverted,
        FileRewindReason.running => r.chatEditResetConversationAndFilesRunning,
      };
}

/// The gate, in the reference's order. [claimed] is the turn header's own answer
/// (`actions.canRewindFiles == true`); when it is false the caller draws nothing at all,
/// which is why this returns null rather than a reason.
FileRewindAvailability? fileRewindAvailabilityFor({
  required bool claimed,
  required int files,
  required bool reverted,
  required bool running,
}) {
  if (!claimed) {
    return null;
  }
  if (files <= 0) {
    return const FileRewindAvailability(FileRewindReason.noFiles);
  }
  if (reverted) {
    return const FileRewindAvailability(FileRewindReason.reverted);
  }
  if (running) {
    return const FileRewindAvailability(FileRewindReason.running);
  }
  return const FileRewindAvailability(FileRewindReason.available);
}

/// What to say when the host refuses the preview.
///
/// The three refusals the engine defines are three different situations, so they
/// get three different sentences rather than one generic failure: a running
/// prompt ("Wait for the current work to stop"), a row that names no turn
/// ("This turn has no reversible file changes"), and a host that does not serve
/// the preview, which has its own key
/// (`chat.changeSummary.rewindDialog.hostUnavailable`) rather than borrowing
/// `chat.edit.resetConversationAndFiles.unavailable`: that sentence names
/// compacting and a pending interaction, and a sentence that names the wrong
/// cause at the moment something breaks is worse than a vague one.
String fileRewindRefusalText(ReevL10n r, FileRewindRefusal refusal) =>
    switch (refusal) {
      FileRewindRefusal.running => r.chatEditResetConversationAndFilesRunning,
      FileRewindRefusal.unresolved =>
        r.chatEditResetConversationAndFilesNoFiles,
      FileRewindRefusal.unsupported =>
        r.chatChangeSummaryRewindDialogHostUnavailable,
      // The store never opened: the same sentence the unsupported case uses, because it is
      // the same thing for the user ("File undo is not available on this device") and the
      // code that got them here is different only to us.
      FileRewindRefusal.unavailable =>
        r.chatChangeSummaryRewindDialogHostUnavailable,
      FileRewindRefusal.stale || FileRewindRefusal.other =>
        r.chatChangeSummaryRewindDialogError,
    };

/// The catalog sentence for one of the host's file reasons
/// (v4/ConversationFileRewindDialog.tsx:35-46). An unknown word falls back to
/// "old checkpoint cannot be safely restored", as the reference does, rather than
/// showing the host's snake_case on screen.
String fileRewindReasonText(ReevL10n r, String? reason) => switch (reason) {
      'bash_ignored' => r.chatChangeSummaryRewindDialogReasonBashIgnored,
      'checkpoint_missing' => r.chatChangeSummaryRewindDialogReasonCheckpointMissing,
      'checkpoint_unreadable' =>
        r.chatChangeSummaryRewindDialogReasonCheckpointUnreadable,
      'external_modified' => r.chatChangeSummaryRewindDialogReasonExternalModified,
      'file_read_failed' => r.chatChangeSummaryRewindDialogReasonFileReadFailed,
      _ => r.chatChangeSummaryRewindDialogReasonUnsupportedCheckpoint,
    };
