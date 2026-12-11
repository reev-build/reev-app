/// The read-only file-rewind preview a turn answers with, and the refusals the
/// host can answer it with.
///
/// The query is `v4/conversation/fileRewindPreview` (reev-protocol/src/hub.rs:1805),
/// served by the hub's `file_rewind_preview` callback (reev-hub/src/rewind.rs:62).
/// It reaches the rewinder's `preview`, which has no restore loop, while the loop
/// that writes lives only in `rewind` (reev-hub/src/rewind.rs:150-181). That split
/// is the point: the app previews with this query and never with `applyFileRewind`,
/// so a preview cannot become an apply.
library;

/// One file in a preview, in whichever of the three lists it landed.
class FileRewindFile {
  const FileRewindFile({
    required this.path,
    this.action,
    this.operationCount = 0,
    this.toolNames = const [],
    this.reason,
    this.message,
  });

  final String path;

  /// 'restore' or 'delete' on a safe file; null on unsafe and ignored ones
  /// (the host only states the action it would take for files it would touch).
  final String? action;

  /// How many recorded operations the rewind would undo for this path.
  final int operationCount;
  final List<String> toolNames;

  /// The host's own reason word. Unsafe files carry one of
  /// checkpoint_missing, checkpoint_unreadable, external_modified,
  /// file_read_failed, unsupported_checkpoint; ignored files carry bash_ignored.
  /// The catalog names all six (chat.changeSummary.rewindDialog.reason.*).
  final String? reason;
  final String? message;

  factory FileRewindFile.fromWire(Object? raw) {
    final m = raw is Map ? raw : const {};
    return FileRewindFile(
      path: '${m['path'] ?? ''}',
      action: m['action'] is String ? m['action'] as String : null,
      operationCount: (m['operationCount'] as num?)?.toInt() ?? 0,
      toolNames: [
        for (final t in (m['toolNames'] as List?) ?? const [])
          if (t is String) t,
      ],
      reason: m['reason'] is String ? m['reason'] as String : null,
      message: m['message'] is String ? m['message'] as String : null,
    );
  }
}

/// What a rewind would do, computed without touching a single file.
class FileRewindPreview {
  const FileRewindPreview({
    required this.canApply,
    this.safeFiles = const [],
    this.unsafeFiles = const [],
    this.ignoredFiles = const [],
  });

  /// The host's own verdict: false when at least one file is unsafe, and the
  /// apply path refuses in exactly that case (reev-hub/src/rewind.rs:158).
  final bool canApply;
  final List<FileRewindFile> safeFiles;
  final List<FileRewindFile> unsafeFiles;
  final List<FileRewindFile> ignoredFiles;

  static const empty = FileRewindPreview(canApply: false);

  /// Reads the preview out of the engine's answer.
  ///
  /// The engine answers `{applied: false, preview: {...}, response: ...}`
  /// (reev-agent-core/src/engine/ops.rs:287-299, reev-hub/src/rewind.rs:173-181),
  /// and the hub forwards its callback's value verbatim
  /// (reev-protocol/src/hub.rs:1817). A host whose callback answers the preview
  /// object itself is therefore read too: anything without a `preview` member
  /// that carries `canApply` is taken as the preview.
  factory FileRewindPreview.fromAnswer(Map<String, dynamic> answer) {
    final inner = answer['preview'];
    final m = inner is Map ? inner : answer;
    List<FileRewindFile> files(Object? list) => [
          for (final f in (list as List?) ?? const []) FileRewindFile.fromWire(f),
        ];
    return FileRewindPreview(
      canApply: m['canApply'] == true,
      safeFiles: files(m['safeFiles']),
      unsafeFiles: files(m['unsafeFiles']),
      ignoredFiles: files(m['ignoredFiles']),
    );
  }
}

/// Why the host refused to preview a rewind.
///
/// These are three different situations with three different next steps, so the
/// app says which one happened instead of one generic failure: wait, there is
/// nothing to undo here, or this host cannot do it at all.
enum FileRewindRefusal {
  /// A prompt is running in the session; the engine refuses to preview mid-turn
  /// (engine/ops.rs:290-292, RpcError::BUSY).
  running,

  /// The target row names no turn, so there is no turn to rewind
  /// (`fault.fileRewindPreview.unresolved`, reev-hub/src/rewind.rs:71).
  unresolved,

  /// The host does not serve the preview at all
  /// (`fault.fileRewindPreview.unsupported`, reev-hub/src/rewind.rs:73-79).
  unsupported,

  /// The host has no rewinder: its snapshot store never opened, so nothing was examined.
  /// Its own code (`fault.command.blocked.fileRewindUnavailable`,
  /// reev-protocol/src/engine_executor.rs) and its own sentence, because "some files are
  /// unsafe" sends the user looking for a file that is fine.
  unavailable,

  /// The client's base revision or log epoch was stale; re-read and retry
  /// (reev-protocol/src/hub.rs:1806-1812).
  stale,

  /// Anything else the host said.
  other,
}

/// The host's refusal, carrying its own code and message verbatim so a report
/// can quote what actually came back.
class FileRewindRefused implements Exception {
  const FileRewindRefused(this.refusal, this.code);
  final FileRewindRefusal refusal;

  /// `code: message` as the transport received it.
  final String code;

  @override
  String toString() => 'FileRewindRefused($refusal, $code)';
}

/// Classifies a refusal by the code the host answers with.
///
/// The engine's BUSY reaches the app wrapped: the host service maps an engine
/// RpcError to `fault.cli.remote` with `-32005: <message>`
/// (reev-protocol/src/services/mod.rs:373), so the numeric code is what
/// identifies a running prompt, and the message is the engine's own words
/// ("Cannot preview a file rewind while a prompt is running").
FileRewindRefusal fileRewindRefusalFor(String code) {
  if (code.contains('fault.fileRewindPreview.unresolved')) {
    return FileRewindRefusal.unresolved;
  }
  if (code.contains('fault.fileRewindPreview.unsupported')) {
    return FileRewindRefusal.unsupported;
  }
  if (code.contains('fault.command.blocked.fileRewindUnavailable')) {
    return FileRewindRefusal.unavailable;
  }
  if (code.contains('proto.staleRevision') || code.contains('proto.staleLogEpoch')) {
    return FileRewindRefusal.stale;
  }
  if (code.contains('-32005') ||
      code.toLowerCase().contains('busy') ||
      code.contains('while a prompt is running')) {
    return FileRewindRefusal.running;
  }
  return FileRewindRefusal.other;
}
