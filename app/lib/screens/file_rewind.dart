/// Whether "Reset chat + files" may be offered on a user message, and why not.
///
/// Ported from the reference's `editWorkspaceRewindAvailability`
/// (v4/ConversationTurnGroup.tsx:1460-1469): the reason is computed in one place,
/// in that precedence order, and the row only renders it. The tooltip's
/// description is the reason in the catalog's own words
/// (v4/ConversationRowView.tsx:989-994), and the four reason strings are the four
/// `chat.edit.resetConversationAndFiles.*` entries the catalog already carries.
///
/// One gate differs from the reference and the difference is the wire, not a
/// choice: the reference also requires `header.actions.canRewindFiles === true`,
/// and no turn header in this tree carries that field (reev-protocol/src/v4_bridge.rs
/// stamps kind/origin/state/startedAt/endedAt/durationMs/turnIndex, plus
/// `fileChanges` when the turn changed something). What stands in for it is
/// whether this build can ask for the preview at all, and a host that cannot
/// answers `fault.fileRewindPreview.unsupported`, which the app says out loud
/// rather than hiding behind a dead button.
library;

import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_state/reev_state.dart';

enum FileRewindReason { available, noFiles, reverted, running, unavailable }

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
        FileRewindReason.unavailable =>
          r.chatEditResetConversationAndFilesUnavailable,
      };
}

/// The gate, in the reference's order. [served] is whether this build can ask
/// for the preview (see the note at the top of the file).
FileRewindAvailability fileRewindAvailabilityFor({
  required int files,
  required bool reverted,
  required bool running,
  required bool served,
}) {
  if (files <= 0) {
    return const FileRewindAvailability(FileRewindReason.noFiles);
  }
  if (reverted) {
    return const FileRewindAvailability(FileRewindReason.reverted);
  }
  if (running) {
    return const FileRewindAvailability(FileRewindReason.running);
  }
  if (!served) {
    return const FileRewindAvailability(FileRewindReason.unavailable);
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
